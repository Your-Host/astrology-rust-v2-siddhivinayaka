//! Core astronomy + shared chart primitives.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use indexmap::IndexMap;
use serde_json::{json, Value};
use std::f64::consts::PI;

use super::constants::*;
use sweph::{Ayanamsha, Body, Flags, HouseSystem};

pub const DEG: f64 = PI / 180.0;

// ---------------------------------------------------------------------------
// Calendar / Julian day
// ---------------------------------------------------------------------------

/// Meeus Julian Day; Gregorian after 1582-10-15 (same convention as the app).
pub fn julian_day(year: i32, month: i32, day: i32, hour: f64) -> f64 {
    let mut y = year;
    let mut m = month;
    let day_frac = day as f64 + hour / 24.0;
    let is_gregorian = (year, month, day) >= (1582, 10, 15);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let b = if is_gregorian {
        let a = (y as f64 / 100.0).floor();
        2.0 - a + (a / 4.0).floor()
    } else {
        0.0
    };
    (365.25 * (y as f64 + 4716.0)).floor()
        + (30.6001 * (m as f64 + 1.0)).floor()
        + day_frac
        + b
        - 1524.5
}

pub fn jd_from_naive(dt: NaiveDateTime) -> f64 {
    let h = dt.hour() as f64
        + dt.minute() as f64 / 60.0
        + dt.second() as f64 / 3600.0
        + dt.nanosecond() as f64 / 3.6e12;
    julian_day(dt.year(), dt.month() as i32, dt.day() as i32, h)
}

/// Julian Day -> Gregorian NaiveDateTime (UT).
pub fn jd_to_datetime(jd: f64) -> NaiveDateTime {
    let z = (jd + 0.5).floor() as i64;
    let f = jd + 0.5 - z as f64;
    let (a, _b) = if z < 2299161 {
        (z, z)
    } else {
        let alpha = ((z as f64 - 1867216.25) / 36524.25).floor() as i64;
        (z + 1 + alpha - alpha / 4, z)
    };
    let b = a + 1524;
    let c = ((b as f64 - 122.1) / 365.25).floor() as i64;
    let d = (365.25 * c as f64).floor() as i64;
    let e = ((b - d) as f64 / 30.6001).floor() as i64;
    let day = (b - d) as f64 - (30.6001 * e as f64).floor();
    let month = if e < 14 { e - 1 } else { e - 13 };
    let year = if month > 2 { c - 4716 } else { c - 4715 };
    let day_int = day.floor() as u32;
    let day_frac = day - day_int as f64;
    let secs = (day_frac * 86400.0).round() as i64;
    let base = NaiveDate::from_ymd_opt(year as i32, month as u32, day_int.max(1))
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2000, 1, 1).unwrap())
        .and_hms_opt(0, 0, 0)
        .unwrap();
    base + Duration::seconds(secs)
}

pub fn fmt_date(dt: NaiveDateTime) -> String {
    dt.format("%d-%b-%Y").to_string()
}
pub fn fmt_date_iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

// ---------------------------------------------------------------------------
// Ephemeris setup
// ---------------------------------------------------------------------------

pub fn init() {
    init_from_dir(std::path::Path::new("."));
}

/// Initialise the ephemeris from an explicit application directory.
/// Looks for `<dir>/ephe` first, then the usual relative fallbacks.
pub fn init_from_dir(dir: &std::path::Path) {
    let mut candidates: Vec<std::path::PathBuf> = vec![dir.join("ephe")];
    candidates.push(dir.join("vortex2").join("ephe"));
    candidates.push(std::path::PathBuf::from("ephe"));
    candidates.push(std::path::PathBuf::from("../ephe"));
    candidates.push(std::path::PathBuf::from("../../ephe"));
    for candidate in candidates {
        if candidate.is_dir() {
            if let Ok(abs) = std::fs::canonicalize(&candidate) {
                let p = abs.to_string_lossy().replace('\\', "/");
                sweph::set_ephe_path(&p);
                break;
            }
        }
    }
    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
}

pub fn ayan_lahiri(jd: f64) -> f64 {
    sweph::ayanamsha(jd, Ayanamsha::Lahiri).unwrap_or(0.0)
}

/// Mean Lahiri (Chitrapaksha) ayanamsa, Indian Government PAC convention.
/// Same quadratic curve as `astro_engine.lahiri_ayanamsa`; used only for the
/// displayed "Lahiri mean" field (positions use the true/nutated value).
pub fn ayan_lahiri_mean(jd: f64) -> f64 {
    let t = (jd - 2451545.0) / 36525.0;
    23.857092356029 + 1.396887963873 * t + 0.000307083525 * t * t
}

/// Mean obliquity of the ecliptic (degrees), same curve as
/// `astro_engine.obliquity_of_ecliptic`; display-only counterpart to the
/// true obliquity used for the ascendant.
pub fn mean_obliquity(jd: f64) -> f64 {
    let t = (jd - 2451545.0) / 36525.0;
    23.4392911 - 0.013004167 * t - 0.000000164 * t * t + 0.000000504 * t * t * t
}

/// Nutation in obliquity (degrees), Meeus low-precision series (< 0.5").
pub fn nutation_obliquity(jd: f64) -> f64 {
    let t = (jd - 2451545.0) / 36525.0;
    let om = ((125.04452 - 1934.136261 * t) % 360.0).to_radians();
    let l_sun = ((280.4665 + 36000.7698 * t) % 360.0).to_radians();
    let l_moon = ((218.3165 + 481267.8813 * t) % 360.0).to_radians();
    let deps = 9.20 * om.cos() + 0.57 * (2.0 * l_sun).cos() + 0.10 * (2.0 * l_moon).cos()
        - 0.09 * (2.0 * om).cos();
    deps / 3600.0
}

/// True obliquity of the ecliptic (mean + nutation), as displayed by the
/// Python engine's ascendant block.
pub fn true_obliquity(jd: f64) -> f64 {
    mean_obliquity(jd) + nutation_obliquity(jd)
}
pub fn ayan_kp(jd: f64) -> f64 {
    sweph::ayanamsha(jd, Ayanamsha::Krishnamurti).unwrap_or(0.0)
}

// ---------------------------------------------------------------------------
// Planet positions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PlanetPos {
    pub name: String,
    pub tropical: f64,
    pub sidereal: f64,
    pub latitude: f64,
    pub speed: f64,
    pub is_retrograde: bool,
    pub is_combust: bool,
}

pub type Planets = IndexMap<String, PlanetPos>;

fn calc_body(jd: f64, body: Body, sidereal: bool) -> (f64, f64, f64) {
    let mut flags = Flags::SWISS;
    if sidereal {
        flags |= Flags::SIDEREAL;
    }
    match sweph::calc_with(jd, body, flags) {
        Ok(p) => (p.longitude.rem_euclid(360.0), p.latitude, p.speed_longitude),
        Err(_) => (0.0, 0.0, 0.0),
    }
}

pub fn calculate_planetary_positions(jd: f64, _lat: f64, _lon: f64) -> Planets {
    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
    let mut out: Planets = IndexMap::new();
    let bodies = [
        ("Sun", Body::Sun),
        ("Moon", Body::Moon),
        ("Mercury", Body::Mercury),
        ("Venus", Body::Venus),
        ("Mars", Body::Mars),
        ("Jupiter", Body::Jupiter),
        ("Saturn", Body::Saturn),
    ];
    for (name, body) in bodies {
        let (trop, lat, speed) = calc_body(jd, body, false);
        let (sid, _, _) = calc_body(jd, body, true);
        out.insert(
            name.to_string(),
            PlanetPos {
                name: name.to_string(),
                tropical: trop,
                sidereal: sid,
                latitude: lat,
                speed,
                is_retrograde: speed < 0.0,
                is_combust: false,
            },
        );
    }

    let (rahu_sid, _, rahu_speed) = calc_body(jd, Body::MeanNode, true);
    let (rahu_trop, _, _) = calc_body(jd, Body::MeanNode, false);
    for (name, trop, sid) in [
        ("Rahu", rahu_trop, rahu_sid),
        ("Ketu", (rahu_trop + 180.0) % 360.0, (rahu_sid + 180.0) % 360.0),
    ] {
        out.insert(
            name.to_string(),
            PlanetPos {
                name: name.to_string(),
                tropical: trop,
                sidereal: sid,
                latitude: 0.0,
                speed: if rahu_speed == 0.0 { -0.05295 } else { -0.05295 },
                is_retrograde: true,
                is_combust: false,
            },
        );
    }

    let sun_lon = out["Sun"].sidereal;
    let merc_retro = out["Mercury"].is_retrograde;
    let venus_retro = out["Venus"].is_retrograde;
    let orbs = [
        ("Moon", 12.0),
        ("Mars", 17.0),
        ("Mercury", if merc_retro { 12.0 } else { 14.0 }),
        ("Jupiter", 11.0),
        ("Venus", if venus_retro { 8.0 } else { 10.0 }),
        ("Saturn", 15.0),
    ];
    for (name, orb) in orbs {
        let p = out.get_mut(name).unwrap();
        let mut diff = (p.sidereal - sun_lon).abs();
        if diff > 180.0 {
            diff = 360.0 - diff;
        }
        p.is_combust = diff <= orb;
    }
    out
}

/// Apparent equatorial coordinates of the Sun (RA, Dec in degrees).
fn sun_equatorial(jd: f64) -> (f64, f64) {
    let flags = Flags::SWISS | Flags::EQUATORIAL;
    match sweph::calc_with(jd, Body::Sun, flags) {
        Ok(p) => (p.longitude.rem_euclid(360.0), p.latitude),
        Err(_) => (0.0, 0.0),
    }
}

fn gmst_deg(jd: f64) -> f64 {
    let t = (jd - 2451545.0) / 36525.0;
    let gmst = 280.46061837
        + 360.98564736629 * (jd - 2451545.0)
        + 0.000387933 * t * t
        - t * t * t / 38710000.0;
    gmst.rem_euclid(360.0)
}

fn sun_altitude(jd: f64, armc0: f64, jd0: f64, lat: f64, lon: f64) -> f64 {
    let (ra, dec) = sun_equatorial(jd);
    let armc = armc0 + 360.98564736629 * (jd - jd0);
    let h = (armc - ra).rem_euclid(360.0);
    let h = if h > 180.0 { h - 360.0 } else { h };
    let sin_alt = (lat * DEG).sin() * (dec * DEG).sin()
        + (lat * DEG).cos() * (dec * DEG).cos() * (h * DEG).cos();
    sin_alt.clamp(-1.0, 1.0).asin() / DEG
}

pub struct SunTimes {
    pub sunrise_str: String,
    pub sunset_str: String,
    pub sunrise_hours: f64,
    pub sunset_hours: f64,
    pub day_duration_hours: f64,
}

fn hms_from_hours(h: f64) -> String {
    // Truncate to whole seconds, matching Python's `strftime("%H:%M:%S")`.
    let mut total = (h.rem_euclid(24.0) * 3600.0) as i64;
    total = total.rem_euclid(86400);
    format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

/// Parse an `HH:MM:SS` string into fractional local hours.
fn hours_from_hms(s: &str) -> Option<f64> {
    let parts: Vec<i64> = s
        .split(':')
        .map(|x| x.trim().parse::<i64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.len() == 3 {
        Some(parts[0] as f64 + parts[1] as f64 / 60.0 + parts[2] as f64 / 3600.0)
    } else {
        None
    }
}

/// Rise/set of the solar disc (upper limb, standard refraction) for the local
/// civil date containing `jd_ut`.
pub fn sun_rise_set(jd_ut: f64, lat: f64, lon: f64, tz_offset: f64) -> SunTimes {
    let utc = jd_to_datetime(jd_ut);
    let local = utc + Duration::seconds((tz_offset * 3600.0).round() as i64);
    let local_midnight = NaiveDate::from_ymd_opt(local.year(), local.month(), local.day())
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let jd0 = jd_from_naive(local_midnight) - tz_offset / 24.0;

    let armc0 = sweph::houses(jd0, lat, lon, HouseSystem::Placidus)
        .map(|h| h.armc)
        .unwrap_or_else(|_| gmst_deg(jd0) + lon);
    let target = -0.8333;

    let step = 1.0 / 96.0; // 15 minutes
    let mut rise: Option<f64> = None;
    let mut set: Option<f64> = None;
    let mut prev_t = jd0;
    let mut prev_a = sun_altitude(jd0, armc0, jd0, lat, lon);
    let mut t = jd0;
    while t < jd0 + 1.0 {
        t += step;
        let a = sun_altitude(t, armc0, jd0, lat, lon);
        if prev_a < target && a >= target && rise.is_none() {
            rise = Some(refine_crossing(prev_t, t, target, armc0, jd0, lat, lon));
        } else if prev_a >= target && a < target && set.is_none() {
            set = Some(refine_crossing(prev_t, t, target, armc0, jd0, lat, lon));
        }
        prev_t = t;
        prev_a = a;
    }

    let to_local_hours = |jd: f64| -> f64 {
        let h = ((jd + tz_offset / 24.0 + 0.5).fract()) * 24.0;
        if h < 0.0 { h + 24.0 } else { h }
    };

    match (rise, set) {
        (Some(r), Some(s)) => {
            let rh = to_local_hours(r);
            let sh = to_local_hours(s);
            let mut dd = sh - rh;
            if dd < 0.0 {
                dd += 24.0;
            }
            SunTimes {
                sunrise_str: hms_from_hours(rh),
                sunset_str: hms_from_hours(sh),
                sunrise_hours: rh,
                sunset_hours: sh,
                day_duration_hours: dd,
            }
        }
        _ => {
            // Polar day/night fallback: no crossing of the horizon.
            let noon_alt = sun_altitude(jd0 + 0.5, armc0, jd0, lat, lon);
            if noon_alt > target {
                SunTimes {
                    sunrise_str: "00:00:00".into(),
                    sunset_str: "23:59:59".into(),
                    sunrise_hours: 0.0,
                    sunset_hours: 24.0,
                    day_duration_hours: 24.0,
                }
            } else {
                SunTimes {
                    sunrise_str: "00:00:00".into(),
                    sunset_str: "00:00:00".into(),
                    sunrise_hours: 0.0,
                    sunset_hours: 0.0,
                    day_duration_hours: 0.0,
                }
            }
        }
    }
}

fn refine_crossing(
    mut lo: f64,
    mut hi: f64,
    target: f64,
    armc0: f64,
    jd0: f64,
    lat: f64,
    lon: f64,
) -> f64 {
    let a_lo = sun_altitude(lo, armc0, jd0, lat, lon) - target;
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        let a_mid = sun_altitude(mid, armc0, jd0, lat, lon) - target;
        if (a_lo < 0.0) == (a_mid < 0.0) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

// ---------------------------------------------------------------------------
// Sign / nakshatra info
// ---------------------------------------------------------------------------

pub fn sign_info(longitude: f64) -> Value {
    let deg = longitude.rem_euclid(360.0);
    let sign_idx = (deg / 30.0).floor() as usize % 12;
    let mut sign_deg = deg % 30.0;
    let mut d = sign_deg.floor() as i32;
    let mut m = ((sign_deg - d as f64) * 60.0).floor() as i32;
    let mut s = (((sign_deg - d as f64) * 60.0 - m as f64) * 60.0).round() as i32;
    if s == 60 {
        s = 59;
    }
    if m == 60 {
        m = 59;
    }
    if d >= 30 {
        d = 29;
        m = 59;
        s = 59;
        sign_deg = 29.9999;
    }
    json!({
        "sign_idx": sign_idx,
        "sign_name": SIGNS[sign_idx],
        "sign_lord": SIGN_LORDS[sign_idx],
        "degree_in_sign": sign_deg,
        "dms": format!("{:02}° {:02}' {:02}\"", d, m, s),
    })
}

pub fn sign_dms(longitude: f64) -> String {
    sign_info(longitude)["dms"].as_str().unwrap_or("").to_string()
}

pub fn nakshatra_info(longitude: f64) -> Value {
    let deg = longitude.rem_euclid(360.0);
    let span = 360.0 / 27.0;
    let nak_idx = (deg / span).floor() as usize % 27;
    let nak_deg = deg % span;
    let pada = (nak_deg / (span / 4.0)).floor() as i32 + 1;
    let info = NAKSHATRAS[nak_idx];
    json!({
        "nak_idx": nak_idx,
        "name": info.0,
        "lord": info.1,
        "pada": pada,
        "progress_pct": (nak_deg / span) * 100.0,
        "deg_in_nak": nak_deg,
    })
}

pub fn nak_idx_of(longitude: f64) -> usize {
    ((longitude.rem_euclid(360.0)) / (360.0 / 27.0)).floor() as usize % 27
}

// ---------------------------------------------------------------------------
// Panchanga
// ---------------------------------------------------------------------------

pub fn calculate_panchanga(
    jd: f64,
    lat: f64,
    lon: f64,
    sun_sid: f64,
    moon_sid: f64,
    utc_dt: NaiveDateTime,
    tz_offset: f64,
) -> Value {
    let diff = (moon_sid - sun_sid).rem_euclid(360.0);
    let tithi_num = (diff / 12.0).floor() as i64 + 1;
    let tithi_deg = diff % 12.0;
    let tithi_pct = (tithi_deg / 12.0) * 100.0;
    let tithi_name = TITHI_NAMES[(tithi_num - 1) as usize];
    let paksha = if tithi_num <= 15 {
        "Shukla (Waxing)"
    } else {
        "Krishna (Waning)"
    };

    let yoga_sum = (sun_sid + moon_sid).rem_euclid(360.0);
    let yoga_span = 360.0 / 27.0;
    let yoga_idx = (yoga_sum / yoga_span).floor() as usize;
    let yoga_name = YOGA_NAMES[yoga_idx.min(26)];
    let yoga_pct = ((yoga_sum % yoga_span) / yoga_span) * 100.0;

    let karana_idx = (diff / 6.0).floor() as i64;
    let karana_name = if karana_idx == 0 {
        "Kintughna"
    } else if (1..=56).contains(&karana_idx) {
        KARANA_NAMES[((karana_idx - 1) % 7) as usize]
    } else if karana_idx == 57 {
        "Shakuni"
    } else if karana_idx == 58 {
        "Chatushpada"
    } else {
        "Naga"
    };

    let st = sun_rise_set(jd, lat, lon, tz_offset);
    let sunrise_str = st.sunrise_str.clone();
    let sunset_str = st.sunset_str.clone();
    // Match the Python engine, which derives the time-of-day comparisons from
    // the displayed (whole-second) sunrise/sunset strings.
    let (sunrise_hours, day_duration_hours) =
        if st.day_duration_hours > 0.0 && st.day_duration_hours < 24.0 {
            let sr = hours_from_hms(&sunrise_str).unwrap_or(st.sunrise_hours);
            let ss = hours_from_hms(&sunset_str).unwrap_or(st.sunset_hours);
            let dd = if ss >= sr {
                ss - sr
            } else {
                st.day_duration_hours
            };
            (sr, dd)
        } else {
            (st.sunrise_hours, st.day_duration_hours)
        };

    let night_duration_hours = 24.0 - day_duration_hours;
    let dina_mana_ghati = day_duration_hours * 2.5;
    let ratri_mana_ghati = night_duration_hours * 2.5;

    let local_dt = utc_dt + Duration::seconds((tz_offset * 3600.0).round() as i64);
    let birth_local_hours = local_dt.hour() as f64
        + local_dt.minute() as f64 / 60.0
        + local_dt.second() as f64 / 3600.0;

    let mut isht_hours = birth_local_hours - sunrise_hours;
    if isht_hours < 0.0 {
        let y = sun_rise_set(jd - 1.0, lat, lon, tz_offset);
        isht_hours = (birth_local_hours + 24.0) - y.sunrise_hours;
    }
    let mut isht_ghati = isht_hours * 2.5;
    let mut ig = isht_ghati.floor() as i64;
    let mut iv = (((isht_ghati - ig as f64) * 60.0).round()) as i64;
    if iv >= 60 {
        ig += 1;
        iv -= 60;
    }
    isht_ghati = ig as f64 + iv as f64 / 60.0;

    let mut day_idx = local_dt.weekday().num_days_from_sunday() as i64 % 7;
    if birth_local_hours < sunrise_hours {
        day_idx = (day_idx - 1).rem_euclid(7);
    }
    let day_idx_us = day_idx as usize;

    let lmt_diff_min = lon * 4.0;
    let utc_total_min = utc_dt.hour() as f64 * 60.0
        + utc_dt.minute() as f64
        + utc_dt.second() as f64 / 60.0;
    let lmt_total_min = (utc_total_min + lmt_diff_min).rem_euclid(24.0 * 60.0);
    let mut lmt_h = (lmt_total_min / 60.0).floor() as i64;
    let mut lmt_m = (lmt_total_min % 60.0).floor() as i64;
    let mut lmt_s = (((lmt_total_min % 1.0) * 60.0).round()) as i64;
    if lmt_s >= 60 {
        lmt_m += 1;
        lmt_s -= 60;
    }
    if lmt_m >= 60 {
        lmt_h = (lmt_h + 1) % 24;
        lmt_m -= 60;
    }
    let lmt_str = format!("{:02}:{:02}:{:02}", lmt_h, lmt_m, lmt_s);

    let standard_meridian = tz_offset * 15.0;
    let local_time_corr_min = (lon - standard_meridian) * 4.0;

    json!({
        "tithi": {"number": tithi_num, "name": tithi_name, "paksha": paksha, "pct": round2(tithi_pct)},
        "yoga": {"name": yoga_name, "index": yoga_idx + 1, "pct": round2(yoga_pct)},
        "karana": {"name": karana_name, "index": karana_idx + 1},
        "vara": {"name": VARAS[day_idx_us], "lord": VARA_LORDS[day_idx_us], "day_idx": day_idx_us},
        "sunrise": sunrise_str,
        "sunset": sunset_str,
        "day_duration": format!("{:.2} hrs ({} Gh {} Vigh)", day_duration_hours, dina_mana_ghati.floor() as i64, ((dina_mana_ghati % 1.0) * 60.0).floor() as i64),
        "night_duration": format!("{:.2} hrs ({} Gh {} Vigh)", night_duration_hours, ratri_mana_ghati.floor() as i64, ((ratri_mana_ghati % 1.0) * 60.0).floor() as i64),
        "ishtkaal": format!("{} Ghati {} Vighati ({:.2} hrs after sunrise)", ig, iv, isht_hours),
        "isht_hours": round4(isht_hours),
        "day_duration_hours": round4(day_duration_hours),
        "lmt": lmt_str,
        "gmt": utc_dt.format("%H:%M:%S").to_string(),
        "local_time_corr": format!("{:+.2} min", local_time_corr_min),
        "war_time_corr": "00:00:00 (None)",
    })
}

pub fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
pub fn round4(x: f64) -> f64 {
    (x * 10000.0).round() / 10000.0
}

// ---------------------------------------------------------------------------
// Ascendant / houses
// ---------------------------------------------------------------------------

pub struct AscData {
    pub tropical: f64,
    pub sidereal: f64,
    pub mc_tropical: f64,
    pub mc_sidereal: f64,
    pub ramc: f64,
    pub obliquity: f64,
    pub ayanamsa: f64,
}

pub fn calculate_ascendant(jd: f64, lat: f64, lon: f64) -> AscData {
    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
    let h_trop = sweph::houses_with(jd, lat, lon, HouseSystem::Placidus, Flags::SWISS).ok();
    // sidereal version of the same cusps
    let h_sid = sweph::houses_with(
        jd,
        lat,
        lon,
        HouseSystem::Placidus,
        Flags::SWISS | Flags::SIDEREAL,
    )
    .ok();
    let (trop, mc_t, ramc, vertex_obliquity) = match &h_trop {
        Some(h) => (h.ascendant, h.midheaven, h.armc, obliquity(jd)),
        None => (0.0, 0.0, 0.0, 23.44),
    };
    let (sid, mc_s) = match &h_sid {
        Some(h) => (h.ascendant, h.midheaven),
        None => ((trop - ayan_lahiri(jd)).rem_euclid(360.0), 0.0),
    };
    AscData {
        tropical: trop.rem_euclid(360.0),
        sidereal: sid.rem_euclid(360.0),
        mc_tropical: mc_t.rem_euclid(360.0),
        mc_sidereal: mc_s.rem_euclid(360.0),
        ramc: ramc.rem_euclid(360.0),
        obliquity: vertex_obliquity,
        ayanamsa: ayan_lahiri(jd),
    }
}

pub fn obliquity(jd: f64) -> f64 {
    let t = (jd - 2451545.0) / 36525.0;
    23.4392911 - 0.013004167 * t - 0.000000164 * t * t + 0.000000504 * t * t * t
}

pub fn calculate_sripati_chalit(lagna_sid: f64, mc_sid: f64) -> Vec<Value> {
    let c1 = lagna_sid.rem_euclid(360.0);
    let c10 = mc_sid.rem_euclid(360.0);
    let c7 = (c1 + 180.0).rem_euclid(360.0);
    let c4 = (c10 + 180.0).rem_euclid(360.0);

    let step_10_1 = (c1 - c10).rem_euclid(360.0) / 3.0;
    let c11 = (c10 + step_10_1).rem_euclid(360.0);
    let c12 = (c11 + step_10_1).rem_euclid(360.0);

    let step_1_4 = (c4 - c1).rem_euclid(360.0) / 3.0;
    let c2 = (c1 + step_1_4).rem_euclid(360.0);
    let c3 = (c2 + step_1_4).rem_euclid(360.0);

    let mids = [
        c1,
        c2,
        c3,
        c4,
        (c11 + 180.0).rem_euclid(360.0),
        (c12 + 180.0).rem_euclid(360.0),
        c7,
        (c2 + 180.0).rem_euclid(360.0),
        (c3 + 180.0).rem_euclid(360.0),
        c10,
        c11,
        c12,
    ];

    let mut out = Vec::with_capacity(12);
    for h in 1..=12usize {
        let prev = if h == 1 { 12 } else { h - 1 };
        let arc_prev = (mids[h - 1] - mids[prev - 1]).rem_euclid(360.0);
        let begin = (mids[prev - 1] + arc_prev / 2.0).rem_euclid(360.0);
        let next = if h == 12 { 1 } else { h + 1 };
        let arc_next = (mids[next - 1] - mids[h - 1]).rem_euclid(360.0);
        let end = (mids[h - 1] + arc_next / 2.0).rem_euclid(360.0);
        let mid_val = mids[h - 1];
        let s_idx = (mid_val / 30.0).floor() as usize % 12;
        let fmt_cusp = |v: f64| -> String {
            format!(
                "{}:{:02}°{:02}'",
                (v / 30.0).floor() as i64 + 1,
                (v % 30.0) as i64,
                ((v % 1.0) * 60.0) as i64
            )
        };
        out.push(json!({
            "house": h,
            "mid": mid_val,
            "begin": begin,
            "end": end,
            "sign": SIGNS[s_idx],
            "mid_sign": s_idx,
            "mid_deg": mid_val % 30.0,
            "begin_str": fmt_cusp(begin),
            "mid_str": fmt_cusp(mid_val),
            "end_str": fmt_cusp(end),
        }));
    }
    out
}

pub fn kp_sub_and_subsub(nak_lord: &str, deg_in_nak: f64) -> (String, String) {
    let nak_span_deg = 800.0 / 60.0;
    let start_idx = KP_SUB_LORDS_ORDER.iter().position(|&x| x == nak_lord).unwrap_or(0);

    let mut curr_deg = 0.0;
    let mut sub_lord = String::new();
    let mut sub_start = 0.0;
    let mut sub_span = 0.0;
    for i in 0..9 {
        let lord = KP_SUB_LORDS_ORDER[(start_idx + i) % 9];
        let s_deg = nak_span_deg * (vimshottari_years(lord) / 120.0);
        if curr_deg <= deg_in_nak && deg_in_nak < curr_deg + s_deg {
            sub_lord = lord.to_string();
            sub_start = curr_deg;
            sub_span = s_deg;
            break;
        }
        curr_deg += s_deg;
    }
    if sub_lord.is_empty() {
        sub_lord = KP_SUB_LORDS_ORDER[(start_idx + 8) % 9].to_string();
        sub_start = curr_deg - sub_span;
        sub_span = sub_span.max(0.0);
    }

    let offset_in_sub = deg_in_nak - sub_start;
    let ss_start_idx = KP_SUB_LORDS_ORDER
        .iter()
        .position(|&x| x == sub_lord)
        .unwrap_or(0);
    let mut curr_ss = 0.0;
    let mut sub_sub = String::new();
    for j in 0..9 {
        let ss_l = KP_SUB_LORDS_ORDER[(ss_start_idx + j) % 9];
        let ss_deg = sub_span * (vimshottari_years(ss_l) / 120.0);
        if curr_ss <= offset_in_sub && offset_in_sub < curr_ss + ss_deg {
            sub_sub = ss_l.to_string();
            break;
        }
        curr_ss += ss_deg;
    }
    if sub_sub.is_empty() {
        sub_sub = KP_SUB_LORDS_ORDER[(ss_start_idx + 8) % 9].to_string();
    }
    (sub_lord, sub_sub)
}

pub fn calculate_placidus_kp_cusps(
    jd: f64,
    lat: f64,
    lon: f64,
    _ayan_jd: f64,
) -> Vec<Value> {
    sweph::set_sidereal_mode(Ayanamsha::Krishnamurti);
    let houses = sweph::houses_with(
        jd,
        lat,
        lon,
        HouseSystem::Placidus,
        Flags::SWISS | Flags::SIDEREAL,
    );
    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
    let cusps = match houses {
        Ok(h) => h.cusps,
        Err(_) => [0.0; 12],
    };
    let nak_span = 360.0 / 27.0;
    let mut out = Vec::with_capacity(12);
    for h in 0..12usize {
        let cusp_sid = cusps[h].rem_euclid(360.0);
        let sign_idx = (cusp_sid / 30.0).floor() as usize % 12;
        let sign_lord = SIGN_LORDS[sign_idx];
        let nak_idx = (cusp_sid / nak_span).floor() as usize % 27;
        let nak_lord = NAKSHATRAS[nak_idx].1;
        let deg_in_nak = cusp_sid % nak_span;
        let (sub_lord, sub_sub) = kp_sub_and_subsub(nak_lord, deg_in_nak);

        let si = sign_info(cusp_sid);
        out.push(json!({
            "cusp": h + 1,
            "degree": cusp_sid,
            "sign": sign_short(sign_idx),
            "sign_lord": sign_lord,
            "nakshatra": NAKSHATRAS[nak_idx].0,
            "nak_lord": nak_lord,
            "sub_lord": sub_lord,
            "sub_sub_lord": sub_sub,
            "dms": si["dms"],
        }));
    }
    out
}

// ---------------------------------------------------------------------------
// Shodashvargas
// ---------------------------------------------------------------------------

pub fn calculate_shodashvargas(longitude: f64) -> IndexMap<&'static str, usize> {
    let deg = longitude.rem_euclid(360.0);
    let sign = (deg / 30.0).floor() as usize % 12;
    let d = deg % 30.0;
    let is_odd = sign % 2 == 0;

    let d1 = sign;
    let d2 = if is_odd {
        if d < 15.0 { 4 } else { 3 }
    } else if d < 15.0 {
        3
    } else {
        4
    };
    let part3 = (d / 10.0).floor() as usize;
    let d3 = (sign + part3 * 4) % 12;
    let part4 = (d / 7.5).floor() as usize;
    let d4 = (sign + part4 * 3) % 12;
    let part7 = ((d * 7.0) / 30.0).floor() as usize;
    let d7 = if is_odd {
        (sign + part7) % 12
    } else {
        (sign + 6 + part7) % 12
    };
    let part9 = ((d * 9.0) / 30.0).floor() as usize;
    let triplicity = sign % 4;
    let base9 = match triplicity {
        0 => 0,
        1 => 9,
        2 => 6,
        _ => 3,
    };
    let d9 = (base9 + part9) % 12;
    let part10 = (d / 3.0).floor() as usize;
    let d10 = if is_odd {
        (sign + part10) % 12
    } else {
        (sign + 8 + part10) % 12
    };
    let part12 = (d / 2.5).floor() as usize;
    let d12 = (sign + part12) % 12;
    let part16 = (d / (30.0 / 16.0)).floor() as usize;
    let modality = sign % 3;
    let base16 = match modality {
        0 => 0,
        1 => 4,
        _ => 8,
    };
    let d16 = (base16 + part16) % 12;
    let part20 = (d / 1.5).floor() as usize;
    let base20 = match modality {
        0 => 0,
        1 => 8,
        _ => 4,
    };
    let d20 = (base20 + part20) % 12;
    let part24 = (d / 1.25).floor() as usize;
    let base24 = if is_odd { 4 } else { 3 };
    let d24 = (base24 + part24) % 12;
    let part27 = ((d * 27.0) / 30.0).floor() as usize;
    let base27 = triplicity * 3;
    let d27 = (base27 + part27) % 12;

    let d30 = if is_odd {
        if d < 5.0 {
            0
        } else if d < 10.0 {
            10
        } else if d < 18.0 {
            8
        } else if d < 25.0 {
            2
        } else {
            6
        }
    } else if d < 5.0 {
        1
    } else if d < 12.0 {
        5
    } else if d < 20.0 {
        11
    } else if d < 25.0 {
        9
    } else {
        7
    };

    let part40 = (d / 0.75).floor() as usize;
    let base40 = if is_odd { 0 } else { 6 };
    let d40 = (base40 + part40) % 12;
    let part45 = ((d * 45.0) / 30.0).floor() as usize;
    let d45 = (base16 + part45) % 12;
    let part60 = (d / 0.5).floor() as usize;
    let d60 = if is_odd {
        (sign + part60) % 12
    } else {
        (sign + 6 + part60) % 12
    };

    let mut out = IndexMap::new();
    out.insert("D1", d1);
    out.insert("D2", d2);
    out.insert("D3", d3);
    out.insert("D4", d4);
    out.insert("D7", d7);
    out.insert("D9", d9);
    out.insert("D10", d10);
    out.insert("D12", d12);
    out.insert("D16", d16);
    out.insert("D20", d20);
    out.insert("D24", d24);
    out.insert("D27", d27);
    out.insert("D30", d30);
    out.insert("D40", d40);
    out.insert("D45", d45);
    out.insert("D60", d60);
    out
}

pub fn vargas_json(longitude: f64) -> Value {
    let v = calculate_shodashvargas(longitude);
    let mut m = serde_json::Map::new();
    for (k, val) in v {
        m.insert(k.to_string(), json!(val));
    }
    Value::Object(m)
}

// ---------------------------------------------------------------------------
// Friendship (permanent / temporal / panchadha)
// ---------------------------------------------------------------------------

pub fn permanent_friendship() -> Value {
    let mut out = serde_json::Map::new();
    for p in SEVEN_PLANETS {
        let (f, n, e) = naisargika_friendship(p);
        out.insert(
            p.to_string(),
            json!({"friends": f, "neutrals": n, "enemies": e}),
        );
    }
    Value::Object(out)
}

pub fn temporal_and_panchadha(planets: &Planets) -> (Value, Value) {
    let sign_of = |p: &str| -> usize { (planets[p].sidereal / 30.0).floor() as usize % 12 };
    let mut tat = serde_json::Map::new();
    let mut pan = serde_json::Map::new();
    for &p1 in SEVEN_PLANETS.iter() {
        let s1 = sign_of(p1);
        let (pf, _pn, pe) = naisargika_friendship(p1);
        let mut t_row = serde_json::Map::new();
        let mut p_row = serde_json::Map::new();
        for &p2 in SEVEN_PLANETS.iter() {
            if p1 == p2 {
                t_row.insert(p2.to_string(), json!("Self"));
                p_row.insert(p2.to_string(), json!("Self"));
                continue;
            }
            let s2 = sign_of(p2);
            let dist = (s2 + 12 - s1) % 12;
            let is_temp_friend = matches!(dist, 1 | 2 | 3 | 9 | 10 | 11);
            t_row.insert(
                p2.to_string(),
                json!(if is_temp_friend {
                    "Mitra (Friend)"
                } else {
                    "Shatru (Enemy)"
                }),
            );
            let perm_score = if pf.contains(&p2) {
                1
            } else if pe.contains(&p2) {
                -1
            } else {
                0
            };
            let combined = perm_score + if is_temp_friend { 1 } else { -1 };
            let status = match combined {
                2 => "Adhi-Mitra (Great Friend)",
                1 => "Mitra (Friend)",
                0 => "Sama (Neutral)",
                -1 => "Shatru (Enemy)",
                _ => "Adhi-Shatru (Great Enemy)",
            };
            p_row.insert(p2.to_string(), json!(status));
        }
        tat.insert(p1.to_string(), Value::Object(t_row));
        pan.insert(p1.to_string(), Value::Object(p_row));
    }
    (Value::Object(tat), Value::Object(pan))
}

// ---------------------------------------------------------------------------
// Jaimini karakas + avasthas
// ---------------------------------------------------------------------------

pub fn calculate_jaimini_karakas(planets: &Planets, panchadha: &Value) -> Value {
    let eligible = SEVEN_PLANETS;
    let mut planet_degrees: Vec<(f64, &str)> = eligible
        .iter()
        .map(|&p| (planets[p].sidereal % 30.0, p))
        .collect();
    planet_degrees.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let karaka_names = [
        ("Atmakaraka (AK)", "Soul, Self, Destiny"),
        ("Amatyakaraka (AmK)", "Career, Intellect, Mind"),
        ("Bhratrukaraka (BK)", "Siblings, Courage, Father"),
        ("Matrukaraka (MK)", "Mother, Home, Assets"),
        ("Putrakaraka (PK)", "Children, Wisdom, Creativity"),
        ("Gnatikaraka (GK)", "Obstacles, Enemies, Diseases"),
        ("Darakaraka (DK)", "Spouse, Relationships, Partner"),
    ];

    let mut chara = Vec::new();
    for i in 0..7 {
        let (deg, p) = planet_degrees[i];
        chara.push(json!({
            "code": karaka_names[i].0.split(' ').next().unwrap_or(""),
            "title": karaka_names[i].0,
            "significance": karaka_names[i].1,
            "planet": p,
            "degree": deg,
            "dms": format!("{:02}° {:02}'", deg as i64, ((deg % 1.0) * 60.0) as i64),
        }));
    }

    let ak_planet = planet_degrees[0].1;
    let ak_lon = planets[ak_planet].sidereal;
    let ak_d9 = calculate_shodashvargas(ak_lon)["D9"];

    let mut avasthas = serde_json::Map::new();
    for &p in eligible.iter() {
        let lon = planets[p].sidereal;
        let sign = (lon / 30.0).floor() as usize % 12;
        let d = lon % 30.0;
        let is_odd = sign % 2 == 0;
        let b_idx = ((d / 6.0).floor() as usize).min(4);
        let baladi_odd = [
            "Bala (Infant)",
            "Kumara (Youth)",
            "Yuva (Adult)",
            "Vriddha (Old)",
            "Mrita (Dead)",
        ];
        let baladi_even = [
            "Mrita (Dead)",
            "Vriddha (Old)",
            "Yuva (Adult)",
            "Kumara (Youth)",
            "Bala (Infant)",
        ];
        let baladi = if is_odd { baladi_odd[b_idx] } else { baladi_even[b_idx] };

        let (ex_sign, _) = planet_exaltation(p);
        let (deb_sign, _) = planet_debilitation(p);
        let own_sign = SIGN_LORDS[sign] == p;
        let sign_lord = SIGN_LORDS[sign];

        let jagratadi = if sign == ex_sign || own_sign {
            "Jagrat (Awake)"
        } else if sign == deb_sign
            || naisargika_friendship(p).2.contains(&sign_lord)
        {
            "Sushupti (Sleeping)"
        } else {
            "Swapna (Dreaming)"
        };

        let is_combust = planets[p].is_combust;
        let rel = panchadha[p]
            .get(sign_lord)
            .and_then(|v| v.as_str())
            .unwrap_or("Sama");

        let mut afflicted = false;
        for mal in ["Mars", "Saturn", "Rahu", "Ketu"] {
            if mal != p {
                let mut diff = (planets[mal].sidereal - lon).abs();
                if diff > 180.0 {
                    diff = 360.0 - diff;
                }
                if diff <= 3.0 {
                    afflicted = true;
                    break;
                }
            }
        }

        let deeptadi = if sign == ex_sign {
            "Deepta (Exalted)"
        } else if own_sign {
            "Svastha (Own House)"
        } else if sign == deb_sign {
            "Dukhita (Debilitated)"
        } else if is_combust {
            "Vikala (Combust)"
        } else if afflicted {
            "Peedita (Afflicted)"
        } else if rel.contains("Adhi-Mitra") || rel.contains("Mitra") {
            "Mudita (Friendly)"
        } else if rel.contains("Adhi-Shatru")
            || rel.contains("Shatru")
            || naisargika_friendship(p).2.contains(&sign_lord)
        {
            "Dina (Enemy Sign)"
        } else {
            "Shanta (Neutral)"
        };

        avasthas.insert(
            p.to_string(),
            json!({"baladi": baladi, "jagratadi": jagratadi, "deeptadi": deeptadi}),
        );
    }

    json!({
        "chara_karakas": chara,
        "atmakaraka": ak_planet,
        "karakamsa_sign": ak_d9,
        "karakamsa_sign_name": SIGNS[ak_d9],
        "avasthas": avasthas,
    })
}

// ---------------------------------------------------------------------------
// Ashtakavarga + aspects
// ---------------------------------------------------------------------------

pub fn calculate_ashtakvarga(planets: &Planets, lagna_sid: f64) -> Value {
    let mut planet_signs: IndexMap<&str, usize> = IndexMap::new();
    for &p in SEVEN_PLANETS.iter() {
        planet_signs.insert(p, (planets[p].sidereal / 30.0).floor() as usize % 12);
    }
    planet_signs.insert("Lagna", (lagna_sid / 30.0).floor() as usize % 12);

    let donor_order = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Lagna"];
    let mut bav: IndexMap<&str, Vec<i64>> = IndexMap::new();
    for &p in SEVEN_PLANETS.iter() {
        bav.insert(p, vec![0; 12]);
    }
    let mut prasthara = serde_json::Map::new();

    for (pi, &p) in SEVEN_PLANETS.iter().enumerate() {
        let rules = ASHTAKVARGA_RULES[pi];
        let mut grid = Vec::new();
        for (d_idx, donor) in donor_order.iter().enumerate() {
            let donor_sign = planet_signs[donor];
            let mut row = vec![0i64; 12];
            for &h in rules[d_idx] {
                let target = (donor_sign + (h - 1)) % 12;
                row[target] = 1;
                bav[p][target] += 1;
            }
            grid.push(json!({"donor": donor, "row": row, "total": row.iter().sum::<i64>()}));
        }
        prasthara.insert(p.to_string(), Value::Array(grid));
    }

    let mut sav = vec![0i64; 12];
    for sign in 0..12 {
        sav[sign] = SEVEN_PLANETS.iter().map(|p| bav[p][sign]).sum();
    }
    let mut bav_json = serde_json::Map::new();
    for (p, row) in &bav {
        bav_json.insert(p.to_string(), json!(row));
    }
    json!({
        "bav": bav_json,
        "sav": sav,
        "prasthara": prasthara,
        "signs": (0..12).map(sign_short).collect::<Vec<_>>(),
    })
}

struct AspectDef {
    name: &'static str,
    angle: f64,
    orb: f64,
    symbol: &'static str,
    nature: &'static str,
}

const ASPECT_DEFS: [AspectDef; 10] = [
    AspectDef { name: "Conjunction", angle: 0.0, orb: 8.0, symbol: "☌", nature: "Major" },
    AspectDef { name: "Semi-Square", angle: 45.0, orb: 2.0, symbol: "∠", nature: "Minor" },
    AspectDef { name: "Sextile", angle: 60.0, orb: 6.0, symbol: "⚹", nature: "Harmonious" },
    AspectDef { name: "Quintile", angle: 72.0, orb: 2.0, symbol: "Q", nature: "Minor" },
    AspectDef { name: "Square", angle: 90.0, orb: 7.0, symbol: "□", nature: "Challenging" },
    AspectDef { name: "Trine", angle: 120.0, orb: 8.0, symbol: "△", nature: "Harmonious" },
    AspectDef { name: "Sesquiquadrate", angle: 135.0, orb: 2.0, symbol: "⚼", nature: "Minor" },
    AspectDef { name: "Quincunx", angle: 150.0, orb: 3.0, symbol: "⚻", nature: "Inconjunct" },
    AspectDef { name: "Opposition", angle: 180.0, orb: 8.0, symbol: "☍", nature: "Polarizing" },
    AspectDef { name: "Nonile", angle: 40.0, orb: 1.5, symbol: "N", nature: "Minor" },
];

pub fn calculate_aspects(planets: &Planets, chalit_cusps: &[Value], kp_cusps: &[Value]) -> Value {
    let sign_of = |p: &str| (planets[p].sidereal / 30.0).floor() as usize % 12;
    let mut vedic = Vec::new();
    for &a in ALL_NINE.iter() {
        let a_sign = sign_of(a);
        let mut targets = vec![((a_sign + 6) % 12, "7th (full)")];
        match a {
            "Mars" => {
                targets.push(((a_sign + 3) % 12, "4th (special)"));
                targets.push(((a_sign + 7) % 12, "8th (special)"));
            }
            "Jupiter" => {
                targets.push(((a_sign + 4) % 12, "5th (special)"));
                targets.push(((a_sign + 8) % 12, "9th (special)"));
            }
            "Saturn" => {
                targets.push(((a_sign + 2) % 12, "3rd (special)"));
                targets.push(((a_sign + 9) % 12, "10th (special)"));
            }
            _ => {}
        }
        for (ts, label) in targets {
            for &o in ALL_NINE.iter() {
                if o == a || sign_of(o) != ts {
                    continue;
                }
                let angle = match label {
                    "4th (special)" => 90,
                    "8th (special)" => 210,
                    "5th (special)" => 120,
                    "9th (special)" => 240,
                    "3rd (special)" => 60,
                    "10th (special)" => 270,
                    _ => 180,
                };
                vedic.push(json!({
                    "planet1": a,
                    "planet2": o,
                    "aspect": format!("Graha Drishti {}", label),
                    "symbol": "◎",
                    "nature": "Vedic",
                    "angle": angle,
                    "actual_diff": round2((planets[o].sidereal - planets[a].sidereal).rem_euclid(360.0)),
                    "orb": 0.0,
                    "weight": 100,
                }));
            }
        }
    }

    let mut planetary = Vec::new();
    for i in 0..ALL_NINE.len() {
        for j in (i + 1)..ALL_NINE.len() {
            let p1 = ALL_NINE[i];
            let p2 = ALL_NINE[j];
            let mut diff = (planets[p1].sidereal - planets[p2].sidereal).abs();
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            for asp in ASPECT_DEFS.iter() {
                let orb = (diff - asp.angle).abs();
                if orb <= asp.orb {
                    let weight = ((1.0 - orb / asp.orb) * 100.0).round() as i64;
                    planetary.push(json!({
                        "planet1": p1, "planet2": p2, "aspect": asp.name, "symbol": asp.symbol,
                        "nature": asp.nature, "angle": asp.angle, "actual_diff": round2(diff),
                        "orb": round2(orb), "weight": weight.max(0),
                    }));
                    break;
                }
            }
        }
    }

    let major: Vec<&AspectDef> = ASPECT_DEFS
        .iter()
        .filter(|a| matches!(a.nature, "Major" | "Harmonious" | "Challenging" | "Polarizing"))
        .collect();

    let mut chalit_aspects = Vec::new();
    for c in chalit_cusps {
        let c_deg = c["mid"].as_f64().unwrap_or(0.0);
        for &p in ALL_NINE.iter() {
            let p_deg = planets[p].sidereal;
            let mut diff = (c_deg - p_deg).abs();
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            for asp in &major {
                let orb = (diff - asp.angle).abs();
                if orb <= asp.orb {
                    chalit_aspects.push(json!({
                        "house": c["house"], "planet": p, "aspect": asp.name, "symbol": asp.symbol,
                        "orb": round2(orb), "weight": (((1.0 - orb / asp.orb) * 100.0).round() as i64).max(0),
                    }));
                    break;
                }
            }
        }
    }

    let mut kp_aspects = Vec::new();
    for kc in kp_cusps {
        let k_deg = kc["degree"].as_f64().unwrap_or(0.0);
        for &p in ALL_NINE.iter() {
            let p_deg = planets[p].sidereal;
            let mut diff = (k_deg - p_deg).abs();
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            for asp in &major {
                let orb = (diff - asp.angle).abs();
                if orb <= asp.orb {
                    kp_aspects.push(json!({
                        "cusp": kc["cusp"], "planet": p, "aspect": asp.name, "symbol": asp.symbol,
                        "orb": round2(orb), "weight": (((1.0 - orb / asp.orb) * 100.0).round() as i64).max(0),
                    }));
                    break;
                }
            }
        }
    }

    json!({
        "planetary_aspects": planetary,
        "vedic_aspects": vedic,
        "chalit_aspects": chalit_aspects,
        "kp_aspects": kp_aspects,
    })
}
