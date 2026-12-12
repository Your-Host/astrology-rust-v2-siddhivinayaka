//! Whole-day ("birth time unknown") verifier, ported from `dob_only.py`.
//!
//! The local birth day is scanned at one-minute resolution. A value is only
//! published when it is identical at every sample AND the nearest cell boundary
//! is farther than the maximum planetary motion inside one sample step.

use std::collections::HashMap;
use std::sync::Mutex;

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use once_cell::sync::Lazy;
use serde_json::{json, Map, Value};

use crate::engine::constants::*;
use crate::engine::core::*;

const PLANET_ORDER: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];
const SCAN_STEP_SECONDS: i64 = 60;
const CHANGE_RESOLUTION_SECONDS: f64 = 0.5;
const NAK_SPAN: f64 = 360.0 / 27.0;
const PADA_SPAN: f64 = NAK_SPAN / 4.0;
const D9_SPAN: f64 = 30.0 / 9.0;

type Cache = Vec<(String, Value)>;
static CACHE: Lazy<Mutex<Cache>> = Lazy::new(|| Mutex::new(Vec::new()));

fn fmt_dms(deg: f64, second_decimals: usize) -> String {
    let mut deg = deg.rem_euclid(360.0);
    let mut d = deg.floor() as i64;
    let minutes_full = (deg - d as f64) * 60.0;
    let mut m = minutes_full.floor() as i64;
    let mut s = (minutes_full - m as f64) * 60.0;
    let eps = 10f64.powi(-(second_decimals as i32)) / 2.0;
    if s >= 60.0 - eps {
        s = 0.0;
        m += 1;
    }
    if m >= 60 {
        m = 0;
        d = (d + 1) % 360;
    }
    let width = 3 + second_decimals;
    format!(
        "{:02}\u{00b0} {:02}' {:0width$.prec$}\"",
        d,
        m,
        s,
        width = width,
        prec = second_decimals
    )
}

fn wrap_delta(a: f64, b: f64) -> f64 {
    let mut d = (a - b).rem_euclid(360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    d
}

fn sep(a: f64, b: f64) -> f64 {
    wrap_delta(a, b).abs()
}

fn boundary_distance(lon: f64, span: f64) -> f64 {
    let x = lon.rem_euclid(span);
    x.min(span - x)
}

fn karana_from_idx(idx: i64) -> String {
    if idx == 0 {
        "Kintughna".to_string()
    } else if (1..=56).contains(&idx) {
        KARANA_NAMES[((idx - 1) % 7) as usize].to_string()
    } else if idx == 57 {
        "Shakuni".to_string()
    } else if idx == 58 {
        "Chatushpada".to_string()
    } else {
        "Naga".to_string()
    }
}

fn vara_idx(t: NaiveDateTime, sunrise_hours: f64) -> usize {
    let mut day_idx = t.weekday().num_days_from_sunday() as i64 % 7;
    let local_hours =
        t.hour() as f64 + t.minute() as f64 / 60.0 + t.second() as f64 / 3600.0;
    if local_hours < sunrise_hours {
        day_idx = (day_idx - 1).rem_euclid(7);
    }
    day_idx as usize
}

fn varas_index(idx: usize) -> &'static str {
    VARAS[idx % 7]
}

fn local_to_jd(local_dt: NaiveDateTime, tz: f64) -> f64 {
    let utc = local_dt - Duration::seconds((tz * 3600.0).round() as i64);
    jd_from_naive(utc)
}

fn positions_at(local_dt: NaiveDateTime, lat: f64, lon: f64, tz: f64) -> (Planets, f64, NaiveDateTime) {
    let utc = local_dt - Duration::seconds((tz * 3600.0).round() as i64);
    let jd = jd_from_naive(utc);
    (calculate_planetary_positions(jd, lat, lon), jd, utc)
}

fn field_value(pos: &Planets, planet: &str, field: &str) -> Value {
    let p = &pos[planet];
    let lon = p.sidereal.rem_euclid(360.0);
    match field {
        "sign" => json!((lon / 30.0).floor() as i64),
        "nak" => json!((lon / NAK_SPAN).floor() as i64),
        "pada" => json!(((lon % NAK_SPAN) / PADA_SPAN).floor() as i64 + 1),
        "retro" => json!(p.is_retrograde),
        "combust" => json!(p.is_combust),
        "d9" => json!(vargas_json(lon)["D9"].as_i64().unwrap_or(0)),
        _ => Value::Null,
    }
}

fn tropical_sign(pos: &Planets, planet: &str) -> i64 {
    (pos[planet].tropical.rem_euclid(360.0) / 30.0).floor() as i64
}

fn combust_orb(pos: &Planets, planet: &str) -> f64 {
    let retro = pos[planet].is_retrograde;
    match planet {
        "Mercury" => {
            if retro {
                12.0
            } else {
                14.0
            }
        }
        "Venus" => {
            if retro {
                8.0
            } else {
                10.0
            }
        }
        "Moon" => 12.0,
        "Mars" => 17.0,
        "Jupiter" => 11.0,
        "Saturn" => 15.0,
        _ => 0.0,
    }
}

fn boundary_series(pos: &Planets, planet: &str, field: &str) -> f64 {
    let p = &pos[planet];
    let lon = p.sidereal;
    match field {
        "sign" => boundary_distance(lon, 30.0),
        "nak" => boundary_distance(lon, NAK_SPAN),
        "pada" => boundary_distance(lon, PADA_SPAN),
        "d9" => boundary_distance(lon, D9_SPAN),
        "retro" => p.speed.abs(),
        "combust" => {
            let sun = pos["Sun"].sidereal;
            let s = sep(lon, sun);
            (s - combust_orb(pos, planet)).abs()
        }
        _ => 0.0,
    }
}

struct Metrics {
    motion_step: f64,
    speed_step: f64,
}

fn sample_metrics(samples: &[Planets], planet: &str) -> Metrics {
    let speeds: Vec<f64> = samples.iter().map(|s| s[planet].speed).collect();
    let max_speed = speeds.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let mut max_dspeed = 0.0_f64;
    for w in speeds.windows(2) {
        max_dspeed = max_dspeed.max((w[1] - w[0]).abs());
    }
    Metrics {
        motion_step: (max_speed / (86400.0 / SCAN_STEP_SECONDS as f64)) * 2.0,
        speed_step: max_dspeed * 2.0,
    }
}

fn proven_constant(values: &[Value], boundaries: &[f64], motion_step: f64) -> (bool, f64) {
    if values.is_empty() {
        return (false, 0.0);
    }
    let first = &values[0];
    if values.iter().any(|v| v != first) {
        return (false, 0.0);
    }
    if boundaries.is_empty() {
        return (false, 0.0);
    }
    let margin = boundaries.iter().fold(f64::INFINITY, |m, x| m.min(*x));
    (margin > motion_step, margin)
}

fn min_boundary(positions: &[Planets], planet: &str, field: &str) -> f64 {
    positions
        .iter()
        .map(|p| boundary_series(p, planet, field))
        .fold(f64::INFINITY, |m, x| m.min(x))
}

fn field_formatter(planet: &str, field: &str) -> Box<dyn Fn(&Value) -> String> {
    let planet = planet.to_string();
    let field = field.to_string();
    Box::new(move |v: &Value| match field.as_str() {
        "sign" => SIGNS[v.as_i64().unwrap_or(0).rem_euclid(12) as usize].to_string(),
        "nak" => {
            let idx = v.as_i64().unwrap_or(0).rem_euclid(27) as usize;
            NAKSHATRAS[idx].0.to_string()
        }
        "pada" => format!("Pada {}", v.as_i64().unwrap_or(0)),
        "retro" => {
            if v.as_bool().unwrap_or(false) {
                "Retrograde (R)".to_string()
            } else {
                "Direct".to_string()
            }
        }
        "combust" => {
            if v.as_bool().unwrap_or(false) {
                "Combust (C)".to_string()
            } else {
                "Not combust".to_string()
            }
        }
        "d9" => format!(
            "D9 {}",
            SIGNS[v.as_i64().unwrap_or(0).rem_euclid(12) as usize]
        ),
        _ => {
            let _ = &planet;
            format!("{:?}", v)
        }
    })
}

fn panchanga_value_from_pos(kind: &str, pos: &Planets, t: NaiveDateTime, sunrise_hours: f64) -> Value {
    if kind == "Vara" {
        return json!(vara_idx(t, sunrise_hours));
    }
    let sun = pos["Sun"].sidereal;
    let moon = pos["Moon"].sidereal;
    let diff = (moon - sun).rem_euclid(360.0);
    match kind {
        "Tithi" => json!((diff / 12.0).floor() as i64 + 1),
        "Yoga" => json!(((sun + moon).rem_euclid(360.0) / NAK_SPAN).floor() as i64),
        "Karana" => json!((diff / 6.0).floor() as i64),
        _ => Value::Null,
    }
}

fn format_tithi(num: i64) -> String {
    let paksha = if num <= 15 { "Shukla" } else { "Krishna" };
    let idx = (num - 1).clamp(0, 29) as usize;
    format!("{} {}", paksha, TITHI_NAMES[idx])
}

fn to_float(value: &Value, default: f64) -> f64 {
    value.as_f64().unwrap_or(default)
}

fn to_float_any(value: &Value, default: f64) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().unwrap_or(default),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(default),
        _ => default,
    }
}

fn iso_seconds(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn clock(t: NaiveDateTime) -> String {
    t.format("%H:%M:%S").to_string()
}

/// One changing series: sampled values, formatter and solved boundaries.
struct ChangeGroup {
    values: Vec<Value>,
    label: String,
    formatter: Box<dyn Fn(&Value) -> String>,
    kind: &'static str, // "planet" | "panchanga"
    planet: Option<String>,
    field: Option<String>,
    panchanga: Option<String>,
    boundaries: Vec<NaiveDateTime>,
}

fn segments_from_boundaries(
    group: &ChangeGroup,
    times: &[NaiveDateTime],
) -> Value {
    let mut segs: Vec<Value> = Vec::new();
    let mut start = times[0];
    let mut cur = group.values[0].clone();
    let day_end = *times.last().unwrap();
    let mut bi = 0usize;
    for i in 1..group.values.len() {
        if group.values[i] != cur {
            let t = *group.boundaries.get(bi).unwrap_or(&day_end);
            bi += 1;
            if t > start {
                segs.push(json!({
                    "value": (group.formatter)(&cur),
                    "start": clock(start),
                    "end": clock(t),
                    "start_iso": iso_seconds(start),
                    "end_iso": iso_seconds(t),
                }));
            }
            start = t;
            cur = group.values[i].clone();
        }
    }
    if start < day_end {
        segs.push(json!({
            "value": (group.formatter)(&cur),
            "start": clock(start),
            "end": "24:00:00",
            "start_iso": iso_seconds(start),
            "end_iso": iso_seconds(day_end),
        }));
    }
    let mut obj = Map::new();
    obj.insert("label".into(), json!(group.label));
    obj.insert("segments".into(), Value::Array(segs));
    if group.kind == "planet" {
        obj.insert("planet".into(), json!(group.planet));
        obj.insert("field".into(), json!(group.field));
        obj.insert("kind".into(), json!("planet"));
    } else {
        obj.insert("kind".into(), json!("panchanga"));
    }
    Value::Object(obj)
}

fn solve_change_group(
    group: &mut ChangeGroup,
    times: &[NaiveDateTime],
    date: NaiveDate,
    lat: f64,
    lon: f64,
    tz: f64,
    sunrise_hours: f64,
) {
    for i in 1..group.values.len() {
        if group.values[i] == group.values[i - 1] {
            continue;
        }
        if group.panchanga.as_deref() == Some("Vara") {
            let rise = date
                .and_hms_opt(0, 0, 0)
                .unwrap()
                + Duration::seconds((sunrise_hours * 3600.0).round() as i64);
            group.boundaries.push(rise);
            continue;
        }
        let mut lo = times[i - 1];
        let mut hi = times[i];
        let v0 = group.values[i - 1].clone();
        while (hi - lo).num_milliseconds() as f64 / 1000.0 > CHANGE_RESOLUTION_SECONDS {
            let mid = lo + Duration::milliseconds((hi - lo).num_milliseconds() / 2);
            let (pos, _, _) = positions_at(mid, lat, lon, tz);
            let val = if group.kind == "planet" {
                field_value(&pos, group.planet.as_deref().unwrap_or("Sun"), group.field.as_deref().unwrap_or("sign"))
            } else {
                panchanga_value_from_pos(
                    group.panchanga.as_deref().unwrap_or("Tithi"),
                    &pos,
                    mid,
                    sunrise_hours,
                )
            };
            if val == v0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        group.boundaries.push(hi);
    }
}

fn panchanga_at(local_dt: NaiveDateTime, lat: f64, lon: f64, tz: f64) -> Value {
    let (pos, jd, utc) = positions_at(local_dt, lat, lon, tz);
    let sun = pos["Sun"].sidereal;
    let moon = pos["Moon"].sidereal;
    calculate_panchanga(jd, lat, lon, sun, moon, utc, tz)
}

fn parse_date(date_str: &str) -> Result<NaiveDate, String> {
    let parts: Vec<i64> = date_str
        .trim()
        .split('-')
        .map(|x| x.trim().parse::<i64>().unwrap_or(i64::MIN))
        .collect();
    if parts.len() != 3 {
        return Err("Date must be a valid YYYY-MM-DD date.".to_string());
    }
    NaiveDate::from_ymd_opt(parts[0] as i32, parts[1] as u32, parts[2] as u32)
        .ok_or_else(|| "Date must be a valid YYYY-MM-DD date.".to_string())
}

fn validate(lat: f64, lon: f64, tz: f64) -> Result<(), String> {
    if !(-90.0..=90.0).contains(&lat) {
        return Err("Latitude must be between -90 and 90 degrees.".to_string());
    }
    if !(-180.0..=180.0).contains(&lon) {
        return Err("Longitude must be between -180 and 180 degrees.".to_string());
    }
    if !(-12.0..=14.0).contains(&tz) {
        return Err("Timezone offset must be between -12 and 14 hours.".to_string());
    }
    Ok(())
}

fn cache_key(date: &str, lat: f64, lon: f64, tz: f64) -> String {
    format!(
        "{}|{:.6}|{:.6}|{:.4}",
        date,
        (lat * 1e6).round() / 1e6,
        (lon * 1e6).round() / 1e6,
        (tz * 1e4).round() / 1e4
    )
}

/// Port of `dob_only.calculate_dob_only(date_str, lat, lon, tz_offset)`.
pub fn calculate_dob_only(
    date_str: &str,
    lat: f64,
    lon: f64,
    tz: f64,
) -> Result<Value, String> {
    let date = parse_date(date_str)?;
    validate(lat, lon, tz)?;
    let key = cache_key(&date.format("%Y-%m-%d").to_string(), lat, lon, tz);
    if let Ok(cache) = CACHE.lock() {
        if let Some((_, v)) = cache.iter().find(|(k, _)| k == &key) {
            return Ok(v.clone());
        }
    }
    let started = std::time::Instant::now();
    let mut result = scan_day(date, lat, lon, tz);
    let seconds = (started.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    result["accuracy"]["compute_seconds"] = json!(seconds);
    if let Ok(mut cache) = CACHE.lock() {
        cache.push((key, result.clone()));
        if cache.len() > 96 {
            cache.remove(0);
        }
    }
    Ok(result)
}

fn scan_day(date: NaiveDate, lat: f64, lon: f64, tz: f64) -> Value {
    let day_start = date.and_hms_opt(0, 0, 0).unwrap();
    let total_seconds = 24 * 3600;
    let mut times: Vec<NaiveDateTime> = Vec::new();
    let mut off = 0i64;
    while off <= total_seconds {
        times.push(day_start + Duration::seconds(off));
        off += SCAN_STEP_SECONDS;
    }

    let positions: Vec<Planets> = times
        .iter()
        .map(|t| positions_at(*t, lat, lon, tz).0)
        .collect();

    let mut lons: HashMap<&str, Vec<f64>> = HashMap::new();
    let mut field_series: HashMap<(&str, &str), Vec<Value>> = HashMap::new();
    let mut tropical_sun: Vec<Value> = Vec::new();
    let mut tropical_sun_lons: Vec<f64> = Vec::new();
    for p in PLANET_ORDER {
        lons.insert(p, Vec::new());
        for f in ["sign", "nak", "pada", "retro", "combust", "d9"] {
            field_series.insert((p, f), Vec::new());
        }
    }
    for (pos, _t) in positions.iter().zip(times.iter()) {
        for p in PLANET_ORDER {
            lons.get_mut(p).unwrap().push(pos[p].sidereal);
            for f in ["sign", "nak", "pada", "retro", "combust", "d9"] {
                let v = field_value(pos, p, f);
                field_series.get_mut(&(p, f)).unwrap().push(v);
            }
        }
        tropical_sun.push(json!(tropical_sign(pos, "Sun")));
        tropical_sun_lons.push(pos["Sun"].tropical);
    }

    let sunrise_hours = {
        let noon = date.and_hms_opt(12, 0, 0).unwrap();
        let p_noon = panchanga_at(noon, lat, lon, tz);
        p_noon
            .get("sunrise")
            .and_then(|v| v.as_str())
            .and_then(|s| {
                let parts: Vec<i64> = s.split(':').filter_map(|x| x.parse().ok()).collect();
                if parts.len() == 3 {
                    Some(parts[0] as f64 + parts[1] as f64 / 60.0 + parts[2] as f64 / 3600.0)
                } else {
                    None
                }
            })
            .unwrap_or(0.0)
    };

    let mut tithi_series: Vec<Value> = Vec::new();
    let mut yoga_series: Vec<Value> = Vec::new();
    let mut karana_series: Vec<Value> = Vec::new();
    let mut vara_series: Vec<Value> = Vec::new();
    let last_idx = times.len() - 1;
    for (idx, (t, pos)) in times.iter().zip(positions.iter()).enumerate() {
        let sun = pos["Sun"].sidereal;
        let moon = pos["Moon"].sidereal;
        let diff = (moon - sun).rem_euclid(360.0);
        tithi_series.push(json!((diff / 12.0).floor() as i64 + 1));
        yoga_series.push(json!(((sun + moon).rem_euclid(360.0) / NAK_SPAN).floor() as i64));
        karana_series.push(json!((diff / 6.0).floor() as i64));
        let vara_t = if idx == last_idx {
            *t - Duration::seconds(1)
        } else {
            *t
        };
        vara_series.push(json!(vara_idx(vara_t, sunrise_hours)));
    }

    let mut planet_entries: Vec<Value> = Vec::new();
    let mut change_groups: Vec<ChangeGroup> = Vec::new();
    let mut fixed_counts = 0i64;
    let mut total_fields = 0i64;

    for p in PLANET_ORDER {
        let metrics = sample_metrics(&positions, p);
        let mut entry = Map::new();
        entry.insert("name".into(), json!(p));
        let mut unstable: Vec<Value> = Vec::new();

        for &(f, label) in &[
            ("sign", "rashi"),
            ("nak", "nakshatra"),
            ("pada", "pada"),
            ("retro", "motion"),
            ("combust", "combustion"),
            ("d9", "D9 rashi"),
        ] {
            total_fields += 1;
            let vals = field_series.get(&(p, f)).cloned().unwrap_or_default();
            let (proven, margin) = if f == "retro" {
                let margin = min_boundary(&positions, p, f);
                proven_constant(&vals, &[margin], metrics.speed_step)
            } else if f == "combust" {
                if matches!(p, "Sun" | "Rahu" | "Ketu") {
                    (true, 999.0)
                } else {
                    let rel_max = positions
                        .iter()
                        .fold(0.0_f64, |m, s| m.max((s[p].speed - s["Sun"].speed).abs()));
                    let margin = min_boundary(&positions, p, f);
                    proven_constant(
                        &vals,
                        &[margin],
                        (rel_max / (86400.0 / SCAN_STEP_SECONDS as f64)) * 2.0,
                    )
                }
            } else {
                let dists: Vec<f64> = positions
                    .iter()
                    .map(|pos| boundary_series(pos, p, f))
                    .collect();
                proven_constant(&vals, &dists, metrics.motion_step)
            };

            let value = if proven {
                fixed_counts += 1;
                vals.first().cloned().unwrap_or(Value::Null)
            } else {
                unstable.push(json!(f));
                change_groups.push(ChangeGroup {
                    values: vals.clone(),
                    label: format!("{} {}", p, label),
                    formatter: field_formatter(p, f),
                    kind: "planet",
                    planet: Some(p.to_string()),
                    field: Some(f.to_string()),
                    panchanga: None,
                    boundaries: Vec::new(),
                });
                Value::Null
            };
            entry.insert(f.into(), value);
            entry.insert(format!("{}_fixed", f), json!(proven));
            entry.insert(format!("{}_margin", f), json!((margin * 1e6).round() / 1e6));
        }

        let sign_fixed = entry
            .get("sign_fixed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if sign_fixed {
            let pad = metrics.motion_step;
            let sign_start = entry
                .get("sign")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as f64
                * 30.0;
            let lons_p = lons.get(p).cloned().unwrap_or_default();
            let lo = (lons_p.iter().fold(f64::INFINITY, |m, x| m.min(*x)) - pad).max(sign_start);
            let hi = (lons_p.iter().fold(f64::NEG_INFINITY, |m, x| m.max(*x)) + pad)
                .min(sign_start + 30.0);
            entry.insert("degree_min".into(), json!((lo * 1e6).round() / 1e6));
            entry.insert("degree_max".into(), json!((hi * 1e6).round() / 1e6));
            entry.insert(
                "degree_range".into(),
                json!(format!(
                    "{} \u{2013} {}",
                    fmt_dms(lo - sign_start, 1),
                    fmt_dms(hi - sign_start, 1)
                )),
            );
        } else {
            entry.insert("degree_min".into(), Value::Null);
            entry.insert("degree_max".into(), Value::Null);
            entry.insert("degree_range".into(), Value::Null);
        }

        let sign_idx = if sign_fixed {
            entry.get("sign").cloned().unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let sign_name = sign_idx
            .as_i64()
            .map(|i| json!(SIGNS[i.rem_euclid(12) as usize]))
            .unwrap_or(Value::Null);
        let sign_lord = sign_idx
            .as_i64()
            .map(|i| json!(SIGN_LORDS[i.rem_euclid(12) as usize]))
            .unwrap_or(Value::Null);
        entry.insert("sign_idx".into(), sign_idx);
        entry.insert("sign_name".into(), sign_name);
        entry.insert("sign_lord".into(), sign_lord);

        let nak_fixed = entry
            .get("nak_fixed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let (nak_name, nak_lord) = if nak_fixed {
            let nk = nakshatra_info(*lons.get(p).and_then(|v| v.first()).unwrap_or(&0.0));
            (nk["name"].clone(), nk["lord"].clone())
        } else {
            (Value::Null, Value::Null)
        };
        entry.insert("nak_name".into(), nak_name);
        entry.insert("nak_lord".into(), nak_lord);

        let d9_fixed = entry
            .get("d9_fixed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let d9_name = if d9_fixed {
            entry
                .get("d9")
                .and_then(|v| v.as_i64())
                .map(|i| json!(SIGNS[i.rem_euclid(12) as usize]))
                .unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        entry.insert("d9_sign_name".into(), d9_name);

        let retro_fixed = entry
            .get("retro_fixed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        entry.insert(
            "is_retrograde".into(),
            if retro_fixed {
                entry.get("retro").cloned().unwrap_or(Value::Null)
            } else {
                Value::Null
            },
        );
        let combust_fixed = entry
            .get("combust_fixed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        entry.insert(
            "is_combust".into(),
            if combust_fixed {
                entry.get("combust").cloned().unwrap_or(Value::Null)
            } else {
                Value::Null
            },
        );
        entry.insert("unstable_fields".into(), Value::Array(unstable));
        planet_entries.push(Value::Object(entry));
    }

    // Western (tropical) Sun sign, only when proven constant.
    let sun_metrics = sample_metrics(&positions, "Sun");
    let western_proven = {
        let dists: Vec<f64> = tropical_sun_lons
            .iter()
            .map(|x| boundary_distance(*x, 30.0))
            .collect();
        proven_constant(&tropical_sun, &dists, sun_metrics.motion_step).0
    };
    let western_sun = if western_proven {
        json!(SIGNS[tropical_sun[0].as_i64().unwrap_or(0).rem_euclid(12) as usize])
    } else {
        Value::Null
    };

    // Panchanga change groups.
    let panchanga_series: [(&str, &[Value], Box<dyn Fn(&Value) -> String>); 4] = [
        (
            "Tithi",
            &tithi_series,
            Box::new(|v: &Value| format_tithi(v.as_i64().unwrap_or(0))),
        ),
        (
            "Yoga",
            &yoga_series,
            Box::new(|v: &Value| {
                YOGA_NAMES[v.as_i64().unwrap_or(0).rem_euclid(27) as usize].to_string()
            }),
        ),
        (
            "Karana",
            &karana_series,
            Box::new(|v: &Value| karana_from_idx(v.as_i64().unwrap_or(0))),
        ),
        (
            "Vara",
            &vara_series,
            Box::new(|v: &Value| varas_index(v.as_u64().unwrap_or(0) as usize).to_string()),
        ),
    ];
    for (label, series, formatter) in panchanga_series {
        let all_same = series
            .iter()
            .all(|v| v == series.first().unwrap_or(&Value::Null));
        if !all_same {
            change_groups.push(ChangeGroup {
                values: series.to_vec(),
                label: label.to_string(),
                formatter,
                kind: "panchanga",
                planet: None,
                field: None,
                panchanga: Some(label.to_string()),
                boundaries: Vec::new(),
            });
        }
    }

    for g in change_groups.iter_mut() {
        solve_change_group(g, &times, date, lat, lon, tz, sunrise_hours);
    }
    let mut changes: Vec<Value> = Vec::new();
    let mut panchanga_changes: Vec<Value> = Vec::new();
    for g in &change_groups {
        let result = segments_from_boundaries(g, &times);
        if g.kind == "planet" {
            changes.push(result);
        } else {
            panchanga_changes.push(result);
        }
    }

    // Exact sunrise panchanga.
    let noon = date.and_hms_opt(12, 0, 0).unwrap();
    let p_noon = panchanga_at(noon, lat, lon, tz);
    let sunrise_str = p_noon.get("sunrise").cloned().unwrap_or(Value::Null);
    let sunset_str = p_noon.get("sunset").cloned().unwrap_or(Value::Null);
    let day_duration_hours = p_noon
        .get("day_duration_hours")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let mut panchanga_at_sunrise = Value::Null;
    if let Some(s) = sunrise_str.as_str() {
        if s != "00:00:00" && day_duration_hours > 0.0 && day_duration_hours < 24.0 {
            let parts: Vec<i64> = s.split(':').filter_map(|x| x.parse().ok()).collect();
            if parts.len() == 3 {
                if let Some(rise_local) = date.and_hms_opt(
                    parts[0] as u32,
                    parts[1] as u32,
                    parts[2] as u32,
                ) {
                    let p_rise = panchanga_at(rise_local, lat, lon, tz);
                    // Vara at sunrise is the weekday of the sunrise instant by
                    // definition. Recomputing the sunrise from `rise_local` can
                    // land one second earlier (clock truncation) and roll the
                    // weekday back, so anchor it to the canonical sunrise hours.
                    let v_idx = vara_idx(rise_local, sunrise_hours);
                    panchanga_at_sunrise = json!({
                        "label": "At local sunrise \u{2014} the day's panchanga, not the birth panchanga",
                        "time": s,
                        "tithi": p_rise.get("tithi").cloned().unwrap_or(Value::Null),
                        "yoga": p_rise.get("yoga").cloned().unwrap_or(Value::Null),
                        "karana": p_rise.get("karana").cloned().unwrap_or(Value::Null),
                        "vara": {"name": VARAS[v_idx], "lord": VARA_LORDS[v_idx], "day_idx": v_idx},
                    });
                }
            }
        }
    }

    let (sunrise_out, sunset_out, day_duration_text, night_duration_text) =
        if day_duration_hours >= 24.0 {
            (
                Value::Null,
                Value::Null,
                "24.00 hrs \u{2014} sun does not set (midnight sun)".to_string(),
                "0.00 hrs".to_string(),
            )
        } else if day_duration_hours <= 0.0 {
            (
                Value::Null,
                Value::Null,
                "0.00 hrs \u{2014} sun does not rise (polar night)".to_string(),
                "24.00 hrs".to_string(),
            )
        } else {
            (
                sunrise_str.clone(),
                sunset_str.clone(),
                p_noon
                    .get("day_duration")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-")
                    .to_string(),
                p_noon
                    .get("night_duration")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-")
                    .to_string(),
            )
        };

    // Ayanamsa range at day boundaries.
    let jd_start = local_to_jd(day_start, tz);
    let jd_end = local_to_jd(day_start + Duration::days(1), tz);
    let ayan_rows = [
        (ayan_lahiri(jd_start), ayan_kp(jd_start)),
        (ayan_lahiri(jd_end), ayan_kp(jd_end)),
    ];
    let lahiri_min = ayan_rows[0].0.min(ayan_rows[1].0);
    let lahiri_max = ayan_rows[0].0.max(ayan_rows[1].0);
    let kp_min = ayan_rows[0].1.min(ayan_rows[1].1);
    let kp_max = ayan_rows[0].1.max(ayan_rows[1].1);

    let get_entry = |name: &str| -> Value {
        planet_entries
            .iter()
            .find(|e| e.get("name").and_then(|v| v.as_str()) == Some(name))
            .cloned()
            .unwrap_or_else(|| json!({}))
    };
    let sun_e = get_entry("Sun");
    let moon_e = get_entry("Moon");

    let birth_details = json!({
        "date": date.format("%Y-%m-%d").to_string(),
        "date_display": date.format("%d-%m-%Y").to_string(),
        "lagna_sign": Value::Null,
        "lagna_dms": Value::Null,
        "lagna_lord": Value::Null,
        "sun_sign_indian": if sun_e.get("sign_fixed").and_then(|v| v.as_bool()).unwrap_or(false) { sun_e.get("sign_name").cloned().unwrap_or(Value::Null) } else { Value::Null },
        "sun_sign_western": western_sun,
        "sun_nakshatra": sun_e.get("nak_name").cloned().unwrap_or(Value::Null),
        "sun_nak_lord": sun_e.get("nak_lord").cloned().unwrap_or(Value::Null),
        "sun_pada": if sun_e.get("pada_fixed").and_then(|v| v.as_bool()).unwrap_or(false) { sun_e.get("pada").cloned().unwrap_or(Value::Null) } else { Value::Null },
        "moon_sign": moon_e.get("sign_name").cloned().unwrap_or(Value::Null),
        "moon_sign_lord": moon_e.get("sign_lord").cloned().unwrap_or(Value::Null),
        "moon_nakshatra": moon_e.get("nak_name").cloned().unwrap_or(Value::Null),
        "moon_nak_lord": moon_e.get("nak_lord").cloned().unwrap_or(Value::Null),
        "moon_pada": if moon_e.get("pada_fixed").and_then(|v| v.as_bool()).unwrap_or(false) { moon_e.get("pada").cloned().unwrap_or(Value::Null) } else { Value::Null },
        "moon_degree_range": if moon_e.get("sign_fixed").and_then(|v| v.as_bool()).unwrap_or(false) { moon_e.get("degree_range").cloned().unwrap_or(Value::Null) } else { Value::Null },
    });

    let unavailable = json!([
        {"item": "Lagna (Ascendant)", "reason": "The ascendant turns through the zodiac every ~24 hours. It cannot be fixed from a date alone."},
        {"item": "12 houses, Chalit & Bhava cusps", "reason": "Every house cusp is measured from the exact ascendant, so houses need the birth time."},
        {"item": "KP cusps, sub-lords & ruling planets", "reason": "KP is built on the Placidus cusps of the birth moment and cannot be calculated without the time."},
        {"item": "Vimshottari, Yogini & Char dasha", "reason": "Dasha balance is measured from the Moon's exact degree and the Lagna; both move through the day."},
        {"item": "Lal Kitab dasha", "reason": "The 35-year cycle is anchored to the exact birth moment."},
        {"item": "Shadbala & Bhavabala", "reason": "Kala Bala and house strength require the birth time and the ascendant."},
        {"item": "Ashtakvarga (BAV/SAV/Prastara)", "reason": "The Lagna is one of the eight bindu donors, so the tables change with the ascendant."},
        {"item": "Aspects on houses / KP cusps", "reason": "House-based aspects depend on cusps derived from the birth time."},
        {"item": "Varshphal (solar return)", "reason": "The solar-return moment is solved from the exact natal Sun longitude, which moves during the day."},
        {"item": "Panchanga at birth (tithi/yoga/karana/vara)", "reason": "These five limbs change during the day; only the sunrise panchanga is shown."},
        {"item": "Ishtkaal, LMT/GMT at birth, sidereal time", "reason": "These are time-of-day measurements."},
        {"item": "Mangal Dosha, Arudha, Argala, Sudarshana, Upagrahas, Gochara houses", "reason": "They are reckoned from the Lagna or from house positions."},
        {"item": "Sade Sati / Panoti timeline", "reason": "Its starting boundary is anchored to the birth moment; it is not certified without time."}
    ]);

    let accuracy = json!({
        "status": "verified",
        "method": "full-day scan + boundary proof",
        "step_seconds": SCAN_STEP_SECONDS,
        "samples": times.len(),
        "window": "00:00:00\u{2013}24:00:00 local time (birth date)",
        "change_resolution_seconds": CHANGE_RESOLUTION_SECONDS,
        "rule": "A value is shown only if it is identical at every sampled moment of the birth day AND the nearest cell boundary is farther than the maximum planetary motion within one sample step. Otherwise it is omitted.",
        "fields_proven_fixed": fixed_counts,
        "fields_checked": total_fields,
        "ephemeris": "Swiss Ephemeris (DE431) \u{2014} arcsecond-level",
    });

    json!({
        "dob_only": true,
        "input": {
            "date": date.format("%Y-%m-%d").to_string(),
            "latitude": lat,
            "longitude": lon,
            "timezone": tz,
            "time": Value::Null,
        },
        "birth_details": birth_details,
        "planets": planet_entries,
        "panchanga_at_sunrise": panchanga_at_sunrise,
        "astronomy": {
            "sunrise": sunrise_out,
            "sunset": sunset_out,
            "day_duration": day_duration_text,
            "night_duration": night_duration_text,
            "lahiri_true_ayanamsa": {
                "value": fmt_dms(ayan_rows[0].0, 2),
                "range": format!("{} \u{2013} {}", fmt_dms(lahiri_min, 2), fmt_dms(lahiri_max, 2)),
                "note": "The ayanamsa moves by less than an arcsecond during the day.",
            },
            "kp_ayanamsa": {
                "value": fmt_dms(ayan_rows[0].1, 2),
                "range": format!("{} \u{2013} {}", fmt_dms(kp_min, 2), fmt_dms(kp_max, 2)),
            },
        },
        "changes": changes,
        "panchanga_changes": panchanga_changes,
        "unavailable": unavailable,
        "accuracy": accuracy,
    })
}

fn fmt_g(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{:.0}", v)
    } else {
        let mut s = format!("{}", v);
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    }
}

/// Port of `dob_only.build_export_text(profile, result)`.
pub fn build_export_text(profile: &Value, data: &Value) -> String {
    let d = data;
    let empty = json!({});
    let b = d.get("birth_details").unwrap_or(&empty);
    let acc = d.get("accuracy").unwrap_or(&empty);
    let astronomy = d.get("astronomy").unwrap_or(&empty);
    let name = profile.get("name").and_then(|v| v.as_str()).unwrap_or("-");
    let gender = profile.get("gender").and_then(|v| v.as_str()).unwrap_or("-");
    let city = profile.get("city").and_then(|v| v.as_str()).unwrap_or("-");
    let lat_f = profile
        .get("latitude")
        .map(|v| to_float_any(v, 0.0))
        .unwrap_or(0.0);
    let lon_f = profile
        .get("longitude")
        .map(|v| to_float_any(v, 0.0))
        .unwrap_or(0.0);
    let tz = profile
        .get("timezone")
        .or_else(|| profile.get("tz_offset"))
        .map(|v| to_float_any(v, 5.5))
        .unwrap_or(5.5);
    let lat_str = format!(
        "{}\u{00b0}{}",
        fmt_g(lat_f.abs()),
        if lat_f >= 0.0 { "N" } else { "S" }
    );
    let lon_str = format!(
        "{}\u{00b0}{}",
        fmt_g(lon_f.abs()),
        if lon_f >= 0.0 { "E" } else { "W" }
    );
    let tz_display = profile
        .get("timezone")
        .or_else(|| profile.get("tz_offset"))
        .map(|v| match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => "5.5".to_string(),
        })
        .unwrap_or_else(|| "5.5".to_string());

    let mut l: Vec<String> = Vec::new();
    l.push("### Birth Detail (Time Unknown)".into());
    l.push(format!("**Name:** {}  ", name));
    l.push(format!(
        "**Date of birth:** {}  ",
        b.get("date_display")
            .or_else(|| b.get("date"))
            .and_then(|v| v.as_str())
            .unwrap_or("-")
    ));
    l.push("**Time of birth:** Not known \u{2014} DOB-only verified report  ".into());
    l.push(format!("**Gender:** {}  ", gender));
    l.push(format!("**Place:** {}  ", city));
    l.push(format!("**Coordinates:** {}, {}  ", lat_str, lon_str));
    l.push(format!(
        "**Timezone:** UTC{}{}",
        if tz >= 0.0 { "+" } else { "" },
        tz_display
    ));
    l.push(String::new());
    l.push("> This report shows only values that are proven identical at every moment of the birth day. Anything that needs the birth time is listed separately and is deliberately not presented as a result.".into());
    l.push(String::new());
    l.push("### Verification".into());
    l.push(format!(
        "- Rule: {}",
        acc.get("rule").and_then(|v| v.as_str()).unwrap_or("-")
    ));
    l.push(format!(
        "- Scan window: {}",
        acc.get("window").and_then(|v| v.as_str()).unwrap_or("-")
    ));
    l.push(format!(
        "- Samples: {} at {} s",
        acc.get("samples").map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
        acc.get("step_seconds").map(|v| v.to_string()).unwrap_or_else(|| "-".into())
    ));
    l.push(format!(
        "- Change resolution: {} s",
        acc.get("change_resolution_seconds").map(|v| v.to_string()).unwrap_or_else(|| "-".into())
    ));
    l.push(format!(
        "- Ephemeris: {}",
        acc.get("ephemeris").and_then(|v| v.as_str()).unwrap_or("-")
    ));
    l.push(String::new());

    l.push("### Stable Birth Values".into());
    l.push("| Planet | Rashi | Degree range | Nakshatra | Pada | Motion | Combust | D9 |".into());
    l.push("|---|---|---|---|---|---|---|---|".into());
    if let Some(planets) = d.get("planets").and_then(|v| v.as_array()) {
        for p in planets {
            let naks = p.get("nak_name").and_then(|v| v.as_str()).unwrap_or("\u{2014}");
            let pada = if p.get("pada_fixed").and_then(|v| v.as_bool()).unwrap_or(false) {
                p.get("pada").map(|v| v.to_string()).unwrap_or_else(|| "\u{2014}".into())
            } else {
                "\u{2014}".to_string()
            };
            let retro = match p.get("is_retrograde") {
                Some(Value::Bool(bt)) => {
                    if *bt { "Retrograde" } else { "Direct" }.to_string()
                }
                _ => "changes".to_string(),
            };
            let combust = match p.get("is_combust") {
                Some(Value::Bool(bt)) => if *bt { "Yes" } else { "No" }.to_string(),
                _ => "changes".to_string(),
            };
            l.push(format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |",
                p.get("name").and_then(|v| v.as_str()).unwrap_or("-"),
                p.get("sign_name").and_then(|v| v.as_str()).unwrap_or("changes in day"),
                p.get("degree_range").and_then(|v| v.as_str()).unwrap_or("\u{2014}"),
                naks,
                pada,
                retro,
                combust,
                p.get("d9_sign_name").and_then(|v| v.as_str()).unwrap_or("\u{2014}"),
            ));
        }
    }
    l.push(String::new());

    if let Some(ps) = d.get("panchanga_at_sunrise").filter(|v| !v.is_null()) {
        l.push("### Panchanga at Sunrise (not the birth panchanga)".into());
        l.push(format!("- Sunrise: {}  ", ps.get("time").and_then(|v| v.as_str()).unwrap_or("-")));
        let t = ps.get("tithi").cloned().unwrap_or_else(|| json!({}));
        let y = ps.get("yoga").cloned().unwrap_or_else(|| json!({}));
        let k = ps.get("karana").cloned().unwrap_or_else(|| json!({}));
        let v = ps.get("vara").cloned().unwrap_or_else(|| json!({}));
        l.push(format!("- Tithi: {}  ", t.get("name").and_then(|v| v.as_str()).unwrap_or("-")));
        l.push(format!("- Yoga: {}  ", y.get("name").and_then(|v| v.as_str()).unwrap_or("-")));
        l.push(format!("- Karana: {}  ", k.get("name").and_then(|v| v.as_str()).unwrap_or("-")));
        l.push(format!("- Vara: {}", v.get("name").and_then(|v| v.as_str()).unwrap_or("-")));
        l.push(String::new());
    }

    l.push("### Astronomy".into());
    l.push(format!("- Sunrise: {}  ", astronomy.get("sunrise").and_then(|v| v.as_str()).unwrap_or("\u{2014}")));
    l.push(format!("- Sunset: {}  ", astronomy.get("sunset").and_then(|v| v.as_str()).unwrap_or("\u{2014}")));
    l.push(format!("- Day length: {}  ", astronomy.get("day_duration").and_then(|v| v.as_str()).unwrap_or("\u{2014}")));
    if let Some(ayan) = astronomy.get("lahiri_true_ayanamsa") {
        l.push(format!(
            "- Lahiri ayanamsa: {}",
            ayan.get("range").and_then(|v| v.as_str()).unwrap_or("-")
        ));
    }
    l.push(String::new());

    let changes = d.get("changes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let pchanges = d.get("panchanga_changes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if !changes.is_empty() || !pchanges.is_empty() {
        l.push("### Changes During the Birth Day".into());
        l.push("These values switch while you were being born. They are shown as day events only, never as your birth value.".into());
        l.push(String::new());
        for seg in changes.iter().chain(pchanges.iter()) {
            l.push(format!(
                "**{}**",
                seg.get("label").and_then(|v| v.as_str()).unwrap_or("-")
            ));
            if let Some(segments) = seg.get("segments").and_then(|v| v.as_array()) {
                for s in segments {
                    l.push(format!(
                        "- {}: {} \u{2013} {}",
                        s.get("value").and_then(|v| v.as_str()).unwrap_or("-"),
                        s.get("start").and_then(|v| v.as_str()).unwrap_or("-"),
                        s.get("end").and_then(|v| v.as_str()).unwrap_or("-")
                    ));
                }
            }
            l.push(String::new());
        }
    }

    l.push("### Not Shown (Requires Birth Time)".into());
    if let Some(items) = d.get("unavailable").and_then(|v| v.as_array()) {
        for item in items {
            l.push(format!(
                "- **{}:** {}  ",
                item.get("item").and_then(|v| v.as_str()).unwrap_or("-"),
                item.get("reason").and_then(|v| v.as_str()).unwrap_or("-")
            ));
        }
    }
    l.push(String::new());
    l.join("\n")
}
