//! Extended modules: Lal Kitab, Sade Sati, Varshphal, upagrahas, gochara,
//! muhurta, Sudarshana, Arudha, Argala, house systems, Mangal dosha.

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Timelike};
use serde_json::{json, Value};
use sweph::{Ayanamsha, Body, Flags, HouseSystem};

use super::constants::*;
use super::core::*;

fn dur_days(days: f64) -> Duration {
    Duration::milliseconds((days * 86_400_000.0).round() as i64)
}

fn ymd(dt: NaiveDateTime) -> String {
    dt.format("%Y-%m-%d").to_string()
}
fn clock(dt: NaiveDateTime) -> String {
    dt.format("%H:%M:%S").to_string()
}

// ---------------------------------------------------------------------------
// Lal Kitab table
// ---------------------------------------------------------------------------

pub fn calculate_lal_kitab_table(planets: &Planets) -> Value {
    let mut fixed_house_occupants: Vec<Vec<&str>> = vec![Vec::new(); 13];
    for &p in ALL_NINE.iter() {
        let sign = (planets[p].sidereal / 30.0).floor() as usize % 12;
        fixed_house_occupants[sign + 1].push(p);
    }
    let exalt: [(&str, usize); 9] = [
        ("Sun", 1),
        ("Moon", 2),
        ("Mars", 10),
        ("Mercury", 6),
        ("Jupiter", 4),
        ("Venus", 12),
        ("Saturn", 7),
        ("Rahu", 3),
        ("Ketu", 9),
    ];
    let debil: [(&str, usize); 9] = [
        ("Sun", 7),
        ("Moon", 8),
        ("Mars", 4),
        ("Mercury", 12),
        ("Jupiter", 10),
        ("Venus", 6),
        ("Saturn", 1),
        ("Rahu", 9),
        ("Ketu", 3),
    ];
    let jaganewala = |p: &str| -> &'static str {
        match p {
            "Sun" => "Mars / Jupiter",
            "Moon" => "Mars",
            "Mars" => "Moon",
            "Mercury" => "Sun / Jupiter",
            "Jupiter" => "Moon",
            "Venus" => "Moon",
            "Saturn" => "Jupiter / Venus",
            "Rahu" => "Mars / Jupiter",
            "Ketu" => "Moon",
            _ => "Jupiter",
        }
    };

    let mut rows = Vec::new();
    for &p in ALL_NINE.iter() {
        let sign = (planets[p].sidereal / 30.0).floor() as usize % 12;
        let house = sign + 1;
        let seventh = ((house + 6 - 1) % 12) + 1;
        let soya = if !fixed_house_occupants[seventh].is_empty() {
            "Jaga Hua (Awake)"
        } else {
            "Soya (Asleep)"
        };
        let ex = exalt.iter().find(|x| x.0 == p).map(|x| x.1).unwrap_or(0);
        let db = debil.iter().find(|x| x.0 == p).map(|x| x.1).unwrap_or(0);
        let nature = if house == ex {
            "Uccha (Exalted in House)"
        } else if house == db {
            "Neecha (Debilitated in House)"
        } else if [6, 8, 12].contains(&house) {
            "Ashubha (Inauspicious House)"
        } else {
            "Shubha (Auspicious)"
        };
        let kismat = if [9, 10, 1].contains(&house) {
            "Kismat ka Graha"
        } else {
            "Sadharan"
        };
        rows.push(json!({
            "planet": p,
            "house": house,
            "sign": sign_short(sign),
            "soya": soya,
            "kismat": kismat,
            "jaganewala": jaganewala(p),
            "nature": nature,
        }));
    }
    Value::Array(rows)
}

// ---------------------------------------------------------------------------
// Sade Sati
// ---------------------------------------------------------------------------

fn saturn_sign(jd: f64) -> usize {
    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
    sweph::calc_with(jd, Body::Saturn, Flags::SWISS | Flags::SIDEREAL)
        .map(|p| ((p.longitude.rem_euclid(360.0)) / 30.0).floor() as usize % 12)
        .unwrap_or(0)
}

pub fn calculate_sade_sati(moon_sid: f64, birth_date: NaiveDateTime, as_of: NaiveDate) -> Value {
    let moon_sign = (moon_sid / 30.0).floor() as usize % 12;
    let s1 = (moon_sign + 11) % 12;
    let s2 = moon_sign;
    let s3 = (moon_sign + 1) % 12;
    let d1 = (moon_sign + 3) % 12;
    let d2 = (moon_sign + 7) % 12;

    let b_jd = jd_from_naive(birth_date);
    let today = as_of;

    let max_days = 95.0 * 365.25;
    let step = 5.0;
    let mut t = b_jd;
    let mut prev_s = saturn_sign(t);
    let mut curr_start_jd = b_jd;
    let mut intervals: Vec<(usize, NaiveDate, NaiveDate)> = Vec::new();

    while (t - b_jd) < max_days {
        t += step;
        let s = saturn_sign(t);
        if s != prev_s {
            let mut low = t - step;
            let mut high = t;
            for _ in 0..10 {
                let mid = (low + high) / 2.0;
                if saturn_sign(mid) == prev_s {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            intervals.push((
                prev_s,
                jd_to_datetime(curr_start_jd).date(),
                jd_to_datetime(high).date(),
            ));
            prev_s = s;
            curr_start_jd = high;
        }
    }
    if (jd_to_datetime(b_jd + max_days).date()) >= jd_to_datetime(curr_start_jd).date() {
        intervals.push((
            prev_s,
            jd_to_datetime(curr_start_jd).date(),
            jd_to_datetime(b_jd + max_days).date(),
        ));
    }

    // Recover true ingress if birth falls inside a Saturn interval.
    if !intervals.is_empty() {
        let sign0 = intervals[0].0;
        let mut back = b_jd;
        let floor = b_jd - 1300.0;
        while back > floor && saturn_sign(back) == sign0 {
            back -= 5.0;
        }
        if back > floor {
            let mut lo = back;
            let mut hi = back + 5.0;
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if saturn_sign(mid) == sign0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            intervals[0].1 = jd_to_datetime(hi).date();
        }
    }

    let status = |sd: NaiveDate, ed: NaiveDate| -> &'static str {
        if today > ed {
            "Past"
        } else if sd <= today && today <= ed {
            "Active"
        } else {
            "Upcoming"
        }
    };

    let mut phases: Vec<Value> = Vec::new();
    let mut cycle_num = 1;
    let mut i = 0usize;

    fn push_phase(
        phases: &mut Vec<Value>,
        cycle_num: usize,
        label: &str,
        sign: usize,
        sd: NaiveDate,
        ed: NaiveDate,
        status: &str,
    ) {
        phases.push(json!({
            "cycle": format!("Cycle {}", cycle_num),
            "phase": label,
            "shani_rashi": sign_short(sign),
            "start": ymd(sd.and_hms_opt(0, 0, 0).unwrap()),
            "end": ymd(ed.and_hms_opt(0, 0, 0).unwrap()),
            "status": status,
        }));
    }

    if !intervals.is_empty() && (intervals[0].0 == s2 || intervals[0].0 == s3) {
        let first = intervals[0].0;
        let (s0, e0) = (intervals[0].1, intervals[0].2);
        if first == s2 {
            phases.push(json!({
                "cycle": format!("Cycle {}", cycle_num),
                "phase": "Peak (2nd Phase - Over Natal Moon)",
                "shani_rashi": sign_short(s2),
                "start": ymd(s0.and_hms_opt(0, 0, 0).unwrap()),
                "end": ymd(e0.and_hms_opt(0, 0, 0).unwrap()),
                "status": status(s0, e0),
            }));
            let mut k = 1usize;
            while k < intervals.len() && intervals[k].0 != s3 {
                k += 1;
            }
            if k < intervals.len() {
                let mut e3 = intervals[k].2;
                let mut m = k + 1;
                while m < intervals.len() && m <= k + 2 {
                    if intervals[m].0 == s3 {
                        e3 = intervals[m].2;
                    }
                    m += 1;
                }
                phases.push(json!({
                    "cycle": format!("Cycle {}", cycle_num),
                    "phase": "Setting (3rd Phase - 2nd from Moon)",
                    "shani_rashi": sign_short(s3),
                    "start": ymd(intervals[k].1.and_hms_opt(0, 0, 0).unwrap()),
                    "end": ymd(e3.and_hms_opt(0, 0, 0).unwrap()),
                    "status": status(intervals[k].1, e3),
                }));
                i = k;
            } else {
                i = 1;
            }
        } else {
            phases.push(json!({
                "cycle": format!("Cycle {}", cycle_num),
                "phase": "Setting (3rd Phase - 2nd from Moon)",
                "shani_rashi": sign_short(s3),
                "start": ymd(s0.and_hms_opt(0, 0, 0).unwrap()),
                "end": ymd(e0.and_hms_opt(0, 0, 0).unwrap()),
                "status": status(s0, e0),
            }));
            i = 1;
        }
        cycle_num += 1;
    }

    while i < intervals.len() {
        let (sign, s_dt, e_dt) = intervals[i];
        if sign == s1 {
            let mut p1_start = Some(s_dt);
            let mut p1_end = Some(e_dt);
            let mut p2_start: Option<NaiveDate> = None;
            let mut p2_end: Option<NaiveDate> = None;
            let mut p3_start: Option<NaiveDate> = None;
            let mut p3_end: Option<NaiveDate> = None;

            let mut j = i + 1;
            while j < intervals.len() && intervals[j].0 != s2 {
                if intervals[j].0 == s1 {
                    p1_end = Some(intervals[j].2);
                }
                j += 1;
            }
            if j < intervals.len() && intervals[j].0 == s2 {
                p2_start = Some(intervals[j].1);
                p2_end = Some(intervals[j].2);
                let mut k = j + 1;
                while k < intervals.len() && intervals[k].0 != s3 {
                    if intervals[k].0 == s2 {
                        p2_end = Some(intervals[k].2);
                    }
                    k += 1;
                }
                if k < intervals.len() && intervals[k].0 == s3 {
                    p3_start = Some(intervals[k].1);
                    p3_end = Some(intervals[k].2);
                    let mut m = k + 1;
                    while m < intervals.len() && m <= k + 2 {
                        if intervals[m].0 == s3 {
                            p3_end = Some(intervals[m].2);
                        }
                        m += 1;
                    }
                    i = k;
                } else {
                    i = j;
                }
            } else {
                i = j;
            }

            let push_label = |phases: &mut Vec<Value>, label: &str, sd: NaiveDate, ed: NaiveDate| {
                let sgn = match label {
                    "Rising (1st Phase - 12th from Moon)" => s1,
                    "Peak (2nd Phase - Over Natal Moon)" => s2,
                    _ => s3,
                };
                push_phase(phases, cycle_num, label, sgn, sd, ed, status(sd, ed));
            };

            if p2_start.is_none() || p3_start.is_none() {
                if let (Some(a), Some(b)) = (p1_start, p1_end) {
                    push_label(&mut phases, "Rising (1st Phase - 12th from Moon)", a, b);
                }
                if let (Some(a), Some(b)) = (p2_start, p2_end) {
                    push_label(&mut phases, "Peak (2nd Phase - Over Natal Moon)", a, b);
                }
                if let (Some(a), Some(b)) = (p3_start, p3_end) {
                    push_label(&mut phases, "Setting (3rd Phase - 2nd from Moon)", a, b);
                }
                cycle_num += 1;
                continue;
            }
            push_label(&mut phases, "Rising (1st Phase - 12th from Moon)", p1_start.unwrap(), p1_end.unwrap());
            push_label(&mut phases, "Peak (2nd Phase - Over Natal Moon)", p2_start.unwrap(), p2_end.unwrap());
            push_label(&mut phases, "Setting (3rd Phase - 2nd from Moon)", p3_start.unwrap(), p3_end.unwrap());
            cycle_num += 1;
        }
        i += 1;
    }

    let mut dhaiya = Vec::new();
    let dhaiya_defs = [
        ("Kantaka Shani (4th from Moon)", d1, "Domestic peace, vehicle caution, career changes"),
        ("Ashtama Shani (8th from Moon)", d2, "Health caution, unexpected shifts, spiritual growth"),
    ];
    for (name, dsign, impact) in dhaiya_defs {
        let periods: Vec<_> = intervals.iter().filter(|x| x.0 == dsign).collect();
        if periods.is_empty() {
            dhaiya.push(json!({
                "name": name, "sign": sign_short(dsign),
                "start": Value::Null, "end": Value::Null, "status": "Beyond scan",
                "duration": "2.5 Years", "impact": impact,
            }));
        } else {
            for (_, sd, ed) in periods {
                let st = if today > *ed {
                    "Past"
                } else if *sd <= today && today <= *ed {
                    "Active"
                } else {
                    "Upcoming"
                };
                dhaiya.push(json!({
                    "name": name,
                    "sign": sign_short(dsign),
                    "start": ymd(sd.and_hms_opt(0, 0, 0).unwrap()),
                    "end": ymd(ed.and_hms_opt(0, 0, 0).unwrap()),
                    "status": st,
                    "duration": format!("{:.2} Years", (*ed - *sd).num_days() as f64 / 365.25),
                    "impact": impact,
                }));
            }
        }
    }

    json!({
        "moon_sign": sign_short(moon_sign),
        "sade_sati_phases": phases,
        "dhaiya_info": dhaiya,
    })
}

// ---------------------------------------------------------------------------
// Varshphal
// ---------------------------------------------------------------------------

pub fn calculate_varshphal(
    natal_sun_sid: f64,
    natal_lagna_sign: usize,
    birth_year: i32,
    target_year: i32,
    lat: f64,
    lon: f64,
    birth_dt: Option<NaiveDateTime>,
    tz_offset: f64,
) -> Value {
    let mut jd_cur = 0.0;
    if let Some(bdt) = birth_dt {
        let approx_local = NaiveDate::from_ymd_opt(target_year, bdt.month(), bdt.day())
            .and_then(|d| d.and_hms_opt(bdt.hour(), bdt.minute(), bdt.second()))
            .or_else(|| {
                NaiveDate::from_ymd_opt(target_year, bdt.month(), 28)
                    .and_then(|d| d.and_hms_opt(bdt.hour(), bdt.minute(), bdt.second()))
            })
            .unwrap_or(bdt);
        let approx_utc = approx_local - Duration::seconds((tz_offset * 3600.0).round() as i64);
        jd_cur = jd_from_naive(approx_utc);
    } else {
        let days_offset = natal_sun_sid.rem_euclid(360.0) / 0.9856;
        let base = NaiveDate::from_ymd_opt(target_year, 4, 14)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let approx_local = base + dur_days(days_offset);
        let approx_utc = approx_local - Duration::seconds((tz_offset * 3600.0).round() as i64);
        jd_cur = jd_from_naive(approx_utc);
    }

    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
    let mut t_cur = jd_cur;
    for _ in 0..25 {
        let cur_sun_sid = sweph::calc_with(t_cur, Body::Sun, Flags::SWISS | Flags::SIDEREAL)
            .map(|p| p.longitude.rem_euclid(360.0))
            .unwrap_or(0.0);
        let mut diff = cur_sun_sid - natal_sun_sid;
        if diff > 180.0 {
            diff -= 360.0;
        } else if diff < -180.0 {
            diff += 360.0;
        }
        if diff.abs() < 1e-6 {
            break;
        }
        t_cur += -diff / 0.9856;
    }
    let exact_jd = t_cur;

    let asc = calculate_ascendant(exact_jd, lat, lon);
    let planets = calculate_planetary_positions(exact_jd, lat, lon);
    let completed_years = target_year - birth_year;
    let muntha_sign = ((natal_lagna_sign as i32 + completed_years) % 12 + 12) as usize % 12;
    let varsha_idx = (asc.sidereal / 30.0).floor() as usize % 12;
    let muntha_house = (muntha_sign + 12 - varsha_idx) % 12 + 1;

    let mut pjson = serde_json::Map::new();
    for &name in ALL_NINE.iter() {
        let p = &planets[name];
        pjson.insert(
            name.to_string(),
            json!({
                "name": name,
                "tropical": p.tropical,
                "sidereal": p.sidereal,
                "latitude": p.latitude,
                "speed": p.speed,
                "is_retrograde": p.is_retrograde,
                "is_combust": p.is_combust,
            }),
        );
    }

    json!({
        "year": target_year,
        "exact_jd": (exact_jd * 100000.0).round() / 100000.0,
        "varshphal_lagna": asc.sidereal,
        "varshphal_lagna_sign": SIGNS[varsha_idx],
        "varshphal_lagna_lord": SIGN_LORDS[varsha_idx],
        "muntha_sign": SIGNS[muntha_sign],
        "muntha_lord": SIGN_LORDS[muntha_sign],
        "muntha_house": muntha_house,
        "planets": pjson,
    })
}

// ---------------------------------------------------------------------------
// Shodashvarga bhava matrix
// ---------------------------------------------------------------------------

pub fn calculate_shodashvarga_bhav_matrix(planets: &Planets, lagna_sid: f64) -> Value {
    let varga_keys = [
        "D1", "D2", "D3", "D4", "D7", "D9", "D10", "D12", "D16", "D20", "D24", "D27", "D30",
        "D40", "D45", "D60",
    ];
    let lagna_vargas = calculate_shodashvargas(lagna_sid);
    let mut matrix = Vec::new();
    for &body in ALL_BODIES_10.iter() {
        let v_map = if body == "Lagna" {
            lagna_vargas.clone()
        } else {
            calculate_shodashvargas(planets[body].sidereal)
        };
        let mut row = serde_json::Map::new();
        row.insert("body".into(), json!(body));
        for k in varga_keys {
            let s_idx = v_map[k];
            let h = (s_idx + 12 - lagna_vargas[k]) % 12 + 1;
            row.insert(k.into(), json!(format!("{} (H{})", sign_short(s_idx), h)));
        }
        matrix.push(Value::Object(row));
    }
    Value::Array(matrix)
}

// ---------------------------------------------------------------------------
// Upagrahas
// ---------------------------------------------------------------------------

fn asc_at_local(dt_local: NaiveDateTime, lat: f64, lon: f64, tz_offset: f64) -> f64 {
    let utc = dt_local - Duration::seconds((tz_offset * 3600.0).round() as i64);
    calculate_ascendant(jd_from_naive(utc), lat, lon).sidereal
}

pub fn calculate_upagrahas(
    birth_dt: NaiveDateTime,
    panchanga: &Value,
    lat: f64,
    lon: f64,
    tz_offset: f64,
    sun_sid: f64,
    lagna_sign_idx: usize,
) -> Value {
    let mut entries: Vec<Value> = Vec::new();
    let mut add = |name: &str, longitude: f64, source: String, extra: Value| {
        let s = sign_info(longitude);
        let n = nakshatra_info(longitude);
        let house = ((longitude / 30.0).floor() as usize % 12 + 12 - lagna_sign_idx) % 12 + 1;
        let mut obj = json!({
            "name": name,
            "longitude": (longitude * 10000.0).round() / 10000.0,
            "sign": s["sign_name"],
            "degree": s["dms"],
            "nakshatra": n["name"],
            "pada": n["pada"],
            "house_from_lagna": house,
            "source": source,
        });
        if let (Some(extra), Some(obj)) = (extra.as_object(), obj.as_object_mut()) {
            for (k, v) in extra {
                obj.insert(k.clone(), v.clone());
            }
        }
        entries.push(obj);
    };

    let dhuma = (sun_sid + 133.0 + 20.0 / 60.0).rem_euclid(360.0);
    let vyatipata = (360.0 - dhuma).rem_euclid(360.0);
    let parivesha = (vyatipata + 180.0).rem_euclid(360.0);
    let indrachapa = (360.0 - parivesha).rem_euclid(360.0);
    let upaketu = (indrachapa + 16.0 + 40.0 / 60.0).rem_euclid(360.0);
    for (nm, val) in [
        ("Dhuma", dhuma),
        ("Vyatipata", vyatipata),
        ("Parivesha", parivesha),
        ("Indrachapa", indrachapa),
        ("Upaketu", upaketu),
    ] {
        add(nm, val, "Surya Siddhanta recursive formula".into(), json!({"is_primary": true}));
    }

    let utc = birth_dt - Duration::seconds((tz_offset * 3600.0).round() as i64);
    let jd = jd_from_naive(utc);
    let rise = sun_rise_set(jd, lat, lon, tz_offset);
    let set_prev = sun_rise_set(jd - 1.0, lat, lon, tz_offset).sunset_hours;
    let rise_next = sun_rise_set(jd + 1.0, lat, lon, tz_offset).sunrise_hours;
    let birth_h = birth_dt.hour() as f64
        + birth_dt.minute() as f64 / 60.0
        + birth_dt.second() as f64 / 3600.0;
    let day_idx = panchanga["vara"]["day_idx"].as_u64().unwrap_or(0) as usize;
    let base = NaiveDate::from_ymd_opt(birth_dt.year(), birth_dt.month(), birth_dt.day())
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();

    let (seg_start, seg_end, seq_start, segment_type) = if rise.sunrise_hours <= birth_h
        && birth_h < rise.sunset_hours
    {
        (
            base + dur_days(rise.sunrise_hours / 24.0),
            base + dur_days(rise.sunset_hours / 24.0),
            day_idx,
            "day",
        )
    } else if birth_h >= rise.sunset_hours {
        (
            base + dur_days(rise.sunset_hours / 24.0),
            base + Duration::days(1) + dur_days(rise_next / 24.0),
            (day_idx + 4) % 7,
            "night",
        )
    } else {
        (
            base - Duration::days(1) + dur_days(set_prev / 24.0),
            base + dur_days(rise.sunrise_hours / 24.0),
            (((day_idx + 7 - 1) % 7) + 4) % 7,
            "night",
        )
    };

    let part = (seg_end - seg_start).num_milliseconds() as f64 / 8.0;
    let sequence: Vec<usize> = (0..8).map(|i| (seq_start + i) % 7).collect();
    let mut seen: Vec<&str> = Vec::new();
    let time_names = [
        ("Sun", "Kaala"),
        ("Mars", "Mrityu"),
        ("Mercury", "Ardhaprahara"),
        ("Jupiter", "Yamaghantaka"),
        ("Saturn", "Gulika"),
    ];
    for (i, lord_idx) in sequence.iter().enumerate() {
        let lord = UPAGRAHA_TIME_LORDS[*lord_idx];
        let start_dt = seg_start + Duration::milliseconds((part * i as f64).round() as i64);
        if let Some((_, name)) = time_names.iter().find(|x| x.0 == lord) {
            let primary = !seen.contains(name);
            seen.push(name);
            let lon_start = asc_at_local(start_dt, lat, lon, tz_offset);
            add(
                name,
                lon_start,
                format!("{} 8-part scheme, part {} ruled by {}", segment_type, i + 1, lord),
                json!({"part": i + 1, "is_primary": primary}),
            );
            if lord == "Saturn" {
                let mid_dt = start_dt + Duration::milliseconds((part / 2.0).round() as i64);
                let lon_mid = asc_at_local(mid_dt, lat, lon, tz_offset);
                add(
                    "Mandi",
                    lon_mid,
                    format!(
                        "{} 8-part scheme, midpoint of Saturn's part",
                        segment_type
                    ),
                    json!({"part": i + 1, "is_primary": true}),
                );
            }
        }
    }

    json!({
        "entries": entries,
        "segment": {
            "type": segment_type,
            "start": seg_start.format("%d-%b-%Y %H:%M:%S").to_string(),
            "end": seg_end.format("%d-%b-%Y %H:%M:%S").to_string(),
            "part_minutes": round2(part / 60000.0),
        },
        "note": "Gulika = ascendant at the start of Saturn's part; Mandi = its midpoint. Dhuma group uses the classical recursive formulas.",
    })
}

// ---------------------------------------------------------------------------
// Gochara
// ---------------------------------------------------------------------------

pub fn calculate_gochara(
    _planets: &Planets,
    lagna_sign_idx: usize,
    natal_moon_sign_idx: usize,
    lat: f64,
    lon: f64,
    tz_offset: f64,
    as_of: NaiveDate,
) -> Value {
    let jd = julian_day(as_of.year(), as_of.month() as i32, as_of.day() as i32, 12.0)
        - tz_offset / 24.0;
    let transit = calculate_planetary_positions(jd, lat, lon);
    let mut rows = Vec::new();
    for &name in ALL_NINE.iter() {
        let sid = transit[name].sidereal;
        let sign = (sid / 30.0).floor() as usize % 12;
        let nak = nakshatra_info(sid);
        let h_moon = (sign + 12 - natal_moon_sign_idx) % 12 + 1;
        let fav = GOCHARA_FAVOURABLE
            .iter()
            .find(|x| x.0 == name)
            .map(|x| x.1.contains(&h_moon))
            .unwrap_or(false);
        rows.push(json!({
            "planet": name,
            "sign": SIGNS[sign],
            "degree": sign_info(sid)["dms"],
            "nakshatra": nak["name"],
            "pada": nak["pada"],
            "house_from_lagna": (sign + 12 - lagna_sign_idx) % 12 + 1,
            "house_from_moon": h_moon,
            "favourable": fav,
            "is_retrograde": transit[name].is_retrograde,
        }));
    }
    let fav_map: serde_json::Map<String, Value> = GOCHARA_FAVOURABLE
        .iter()
        .map(|(p, hs)| (p.to_string(), json!(hs)))
        .collect();
    json!({
        "as_of": as_of.format("%Y-%m-%d").to_string(),
        "positions": rows,
        "favourable_houses_from_moon": Value::Object(fav_map),
        "note": "Classical Gochara favourable houses counted from the natal Moon. Vedha obstruction is not applied.",
    })
}

// ---------------------------------------------------------------------------
// Muhurta
// ---------------------------------------------------------------------------

pub fn calculate_muhurta(lat: f64, lon: f64, tz_offset: f64, as_of: NaiveDate) -> Value {
    let jd = julian_day(as_of.year(), as_of.month() as i32, as_of.day() as i32, 12.0)
        - tz_offset / 24.0;
    let rise = sun_rise_set(jd, lat, lon, tz_offset);
    let rise_next = sun_rise_set(jd + 1.0, lat, lon, tz_offset).sunrise_hours;
    let day_idx = as_of.weekday().num_days_from_sunday() as usize;
    let base = as_of.and_hms_opt(0, 0, 0).unwrap();
    let sunrise = base + dur_days(rise.sunrise_hours / 24.0);
    let sunset = base + dur_days(rise.sunset_hours / 24.0);
    let next_sunrise = base + Duration::days(1) + dur_days(rise_next / 24.0);
    let day_len = (sunset - sunrise).num_milliseconds() as f64 / 8.0;
    let night_len = (next_sunrise - sunset).num_milliseconds() as f64 / 8.0;

    let mut choghadiya = Vec::new();
    let day_start = CHOGHADIYA_DAY_START[day_idx];
    for i in 0..8 {
        let nm = CHOGHADIYA_ORDER[(day_start + i) % 7];
        let start = sunrise + Duration::milliseconds((day_len * i as f64).round() as i64);
        let end = start + Duration::milliseconds(day_len.round() as i64);
        choghadiya.push(json!({
            "period": format!("Day {}", i + 1), "name": nm,
            "start": clock(start), "end": clock(end),
            "quality": if ["Amrit", "Shubh", "Labh", "Char"].contains(&nm) { "Good" } else { "Bad" },
        }));
    }
    let night_start = (day_start + 5) % 7;
    for i in 0..8 {
        let nm = CHOGHADIYA_ORDER[(night_start + i) % 7];
        let start = sunset + Duration::milliseconds((night_len * i as f64).round() as i64);
        let end = start + Duration::milliseconds(night_len.round() as i64);
        choghadiya.push(json!({
            "period": format!("Night {}", i + 1), "name": nm,
            "start": clock(start), "end": clock(end),
            "quality": if ["Amrit", "Shubh", "Labh", "Char"].contains(&nm) { "Good" } else { "Bad" },
        }));
    }

    let mut hora = Vec::new();
    let weekday_lord = VARA_LORDS[day_idx];
    let lord_idx = HORA_ORDER.iter().position(|&x| x == weekday_lord).unwrap_or(0);
    let day_hora_len = (sunset - sunrise).num_milliseconds() as f64 / 12.0;
    let night_hora_len = (next_sunrise - sunset).num_milliseconds() as f64 / 12.0;
    for i in 0..24usize {
        let (start, length, part) = if i < 12 {
            (
                sunrise + Duration::milliseconds((day_hora_len * i as f64).round() as i64),
                day_hora_len,
                "Day",
            )
        } else {
            (
                sunset + Duration::milliseconds((night_hora_len * (i - 12) as f64).round() as i64),
                night_hora_len,
                "Night",
            )
        };
        let lord = HORA_ORDER[(lord_idx + i) % 7];
        hora.push(json!({
            "number": i + 1, "period": part, "lord": lord,
            "start": clock(start),
            "end": clock(start + Duration::milliseconds(length.round() as i64)),
        }));
    }

    let segment = |name: &str, one_based: usize| -> Value {
        let start = sunrise + Duration::milliseconds((day_len * (one_based - 1) as f64).round() as i64);
        json!({
            "name": name, "start": clock(start),
            "end": clock(start + Duration::milliseconds(day_len.round() as i64)),
        })
    };

    json!({
        "date": as_of.format("%Y-%m-%d").to_string(),
        "sunrise": clock(sunrise),
        "sunset": clock(sunset),
        "next_sunrise": clock(next_sunrise),
        "choghadiya": choghadiya,
        "hora": hora,
        "rahu_kaal": segment("Rahu Kaal", RAHU_SEGMENT[day_idx]),
        "yamaganda": segment("Yamaganda", YAMA_SEGMENT[day_idx]),
        "gulika_kaal": segment("Gulika Kaal", GULIKA_SEGMENT[day_idx]),
        "note": "Choghadiya day sequence starts from the weekday lord's segment; night starts five segments later. Rahu/Yama/Gulika Kaal are the fixed 1/8 day segments.",
    })
}

// ---------------------------------------------------------------------------
// Sudarshana / Arudha / Argala / house systems / Mangal dosha
// ---------------------------------------------------------------------------

pub fn calculate_sudarshana_chakra(
    planets: &Planets,
    lagna_sid: f64,
    sun_sid: f64,
    moon_sid: f64,
    birth_dt: NaiveDateTime,
    as_of: NaiveDate,
) -> Value {
    let age = as_of.year() as i64
        - birth_dt.year() as i64
        - if (as_of.month(), as_of.day()) < (birth_dt.month(), birth_dt.day()) {
            1
        } else {
            0
        };
    let age = age.max(0);
    let active_house = (age % 12) as usize + 1;
    let mut wheels = serde_json::Map::new();
    for (label, lon) in [("Lagna", lagna_sid), ("Sun", sun_sid), ("Moon", moon_sid)] {
        let ref_sign = (lon / 30.0).floor() as usize % 12;
        let mut houses = Vec::new();
        for h in 1..=12usize {
            let sign = (ref_sign + h - 1) % 12;
            let occupants: Vec<&str> = ALL_NINE
                .iter()
                .filter(|&&p| (planets[p].sidereal / 30.0).floor() as usize % 12 == sign)
                .copied()
                .collect();
            houses.push(json!({
                "house": h,
                "sign": SIGNS[sign],
                "lord": SIGN_LORDS[sign],
                "planets": occupants,
                "active_for_age": h == active_house,
            }));
        }
        wheels.insert(label.to_string(), Value::Array(houses));
    }
    json!({
        "age": age,
        "active_house": active_house,
        "wheels": wheels,
        "note": "Sudarshana Dasha: one house per year of age, cycling every 12 years, read simultaneously from Lagna, Sun and Moon.",
    })
}

pub fn calculate_arudha_padas(planets: &Planets, lagna_sid: f64) -> Value {
    let lagna_sign = (lagna_sid / 30.0).floor() as usize % 12;
    let sign_of = |p: &str| (planets[p].sidereal / 30.0).floor() as usize % 12;
    let mut padas = serde_json::Map::new();
    let mut a1_sign = 0usize;
    let mut a12_sign = 0usize;
    for h in 1..=12usize {
        let sign = (lagna_sign + h - 1) % 12;
        let lord = SIGN_LORDS[sign];
        let lord_sign = sign_of(lord);
        let distance = (lord_sign + 12 - sign) % 12 + 1;
        let mut arudha = (lord_sign + distance - 1) % 12;
        let mut exception = false;
        if arudha == sign || arudha == (sign + 6) % 12 {
            arudha = (arudha + 10) % 12;
            exception = true;
        }
        if h == 1 {
            a1_sign = arudha;
        }
        if h == 12 {
            a12_sign = arudha;
        }
        padas.insert(
            format!("A{}", h),
            json!({
                "house": h,
                "house_sign": SIGNS[sign],
                "lord": lord,
                "lord_sign": SIGNS[lord_sign],
                "distance": distance,
                "arudha_sign": SIGNS[arudha],
                "arudha_sign_index": arudha,
                "exception_applied": exception,
            }),
        );
    }
    json!({
        "padas": padas,
        "arudha_lagna": SIGNS[a1_sign],
        "upapada_lagna": SIGNS[a12_sign],
        "note": "Arudha = lord's sign plus the same distance again; if it falls in the 1st or 7th from the house, 10 signs are added.",
    })
}

pub fn calculate_argala(planets: &Planets, lagna_sid: f64) -> Value {
    let lagna_sign = (lagna_sid / 30.0).floor() as usize % 12;
    let mut sign_planets: Vec<Vec<&str>> = vec![Vec::new(); 12];
    for &p in ALL_NINE.iter() {
        let s = (planets[p].sidereal / 30.0).floor() as usize % 12;
        sign_planets[s].push(p);
    }
    let argala_pos = [2usize, 4, 11, 5];
    let virodha_pos = [12usize, 10, 3, 9];
    let mut rows = Vec::new();
    for h in 1..=12usize {
        let base = lagna_sign + h - 1;
        let mut arg = serde_json::Map::new();
        let mut vir = serde_json::Map::new();
        let mut arg_count = 0;
        let mut vir_count = 0;
        for pos in argala_pos {
            let v = sign_planets[(base + pos - 1) % 12].clone();
            arg_count += v.len();
            arg.insert(pos.to_string(), json!(v));
        }
        for pos in virodha_pos {
            let v = sign_planets[(base + pos - 1) % 12].clone();
            vir_count += v.len();
            vir.insert(pos.to_string(), json!(v));
        }
        rows.push(json!({
            "house": h,
            "argala": arg,
            "virodhargala": vir,
            "argala_count": arg_count,
            "virodha_count": vir_count,
            "net": arg_count as i64 - vir_count as i64,
        }));
    }
    json!({
        "rows": rows,
        "note": "Argala from the 2nd, 4th, 11th and 5th; Virodhargala from the 12th, 10th, 3rd and 9th. Some schools also count Rahu/Ketu.",
    })
}

fn house_in_cusps(lon: f64, cusps: &[Value], key: &str) -> usize {
    let n = cusps.len();
    for idx in 0..n {
        let beg = cusps[idx][key].as_f64().unwrap_or(0.0).rem_euclid(360.0);
        let end = cusps[(idx + 1) % n][key]
            .as_f64()
            .unwrap_or(0.0)
            .rem_euclid(360.0);
        let hit = if beg < end {
            beg <= lon && lon < end
        } else {
            lon >= beg || lon < end
        };
        if hit {
            return cusps[idx]["house"]
                .as_u64()
                .or_else(|| cusps[idx]["cusp"].as_u64())
                .unwrap_or(idx as u64 + 1) as usize;
        }
    }
    1
}

pub fn calculate_house_systems(
    planets: &Planets,
    lagna_sid: f64,
    chalit_cusps: &[Value],
    kp_cusps: &[Value],
    ayan_lahiri_true: f64,
    ayan_kp: f64,
) -> Value {
    let lagna_sign = (lagna_sid / 30.0).floor() as usize % 12;
    let delta = ayan_lahiri_true - ayan_kp;

    let mut rows = Vec::new();
    // Python iterates its planets dict in insertion order:
    // Sun, Moon, Mercury, Venus, Mars, Jupiter, Saturn, Rahu, Ketu.
    let order = [
        "Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Rahu", "Ketu",
    ];
    for &name in order.iter() {
        let lon = planets[name].sidereal.rem_euclid(360.0);
        let lon_kp = (lon + delta).rem_euclid(360.0);
        let ws = (lon / 30.0).floor() as usize % 12;
        rows.push(json!({
            "name": name,
            "whole_sign": (ws + 12 - lagna_sign) % 12 + 1,
            "equal_house": (((lon - lagna_sid).rem_euclid(360.0)) / 30.0).floor() as usize + 1,
            "sripati_chalit": house_in_cusps(lon, chalit_cusps, "begin"),
            "kp_placidus": house_in_cusps(lon_kp, kp_cusps, "degree"),
        }));
    }

    let mut equal_cusps = Vec::new();
    for h in 0..12usize {
        let begin = (lagna_sid + 30.0 * h as f64).rem_euclid(360.0);
        let info = sign_info(begin);
        equal_cusps.push(json!({
            "house": h + 1,
            "begin": (begin * 10000.0).round() / 10000.0,
            "sign": info["sign_name"],
            "dms": info["dms"],
        }));
    }

    let mut bhava = Vec::new();
    for c in chalit_cusps {
        let begin = c["begin"].as_f64().unwrap_or(0.0);
        let madhya = c["mid"].as_f64().unwrap_or(0.0);
        let end = c["end"].as_f64().unwrap_or(0.0);
        bhava.push(json!({
            "house": c["house"],
            "begin_sandhi": c["begin"],
            "begin_dms": sign_info(begin)["dms"],
            "madhya": c["mid"],
            "madhya_dms": sign_info(madhya)["dms"],
            "end_sandhi": c["end"],
            "end_dms": sign_info(end)["dms"],
        }));
    }

    json!({
        "planets": rows,
        "equal_cusps": equal_cusps,
        "bhava_madhya_sandhi": bhava,
        "note": "Whole-sign and equal houses are added for comparison; Sripati chalit and KP Placidus remain the primary systems.",
    })
}

pub fn calculate_mangal_dosha(planets: &Planets, lagna_sid: f64) -> Value {
    let mars = (planets["Mars"].sidereal / 30.0).floor() as usize % 12;
    let lagna = (lagna_sid / 30.0).floor() as usize % 12;
    let moon = (planets["Moon"].sidereal / 30.0).floor() as usize % 12;
    let venus = (planets["Venus"].sidereal / 30.0).floor() as usize % 12;
    let jup = (planets["Jupiter"].sidereal / 30.0).floor() as usize % 12;
    let refs = [
        ("Lagna", (mars + 12 - lagna) % 12 + 1),
        ("Moon", (mars + 12 - moon) % 12 + 1),
        ("Venus", (mars + 12 - venus) % 12 + 1),
    ];
    let dosha_houses = [1usize, 2, 4, 7, 8, 12];
    let mut flagged = serde_json::Map::new();
    for (k, v) in refs {
        if dosha_houses.contains(&v) {
            flagged.insert(k.to_string(), json!(v));
        }
    }
    let mut cancellations = Vec::new();
    if mars == 0 || mars == 7 {
        cancellations.push("Mars in own sign (Aries/Scorpio)");
    }
    if mars == 9 {
        cancellations.push("Mars exalted in Capricorn");
    }
    if mars == 3 {
        cancellations.push("Mars debilitated in Cancer (some schools cancel)");
    }
    if jup == mars {
        cancellations.push("Jupiter conjunct Mars");
    }
    if [5usize, 7, 9].contains(&((mars + 12 - jup) % 12 + 1)) {
        cancellations.push("Jupiter aspects Mars");
    }
    if moon == mars {
        cancellations.push("Moon conjunct Mars (some schools cancel)");
    }
    if refs[0].1 == 2 && (mars == 2 || mars == 5) {
        cancellations.push("Mars in 2nd in a Mercury sign");
    }
    if refs[0].1 == 12 && (mars == 1 || mars == 6) {
        cancellations.push("Mars in 12th in a Venus sign");
    }
    let houses: serde_json::Map<String, Value> =
        refs.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    json!({
        "has_dosha": !flagged.is_empty(),
        "mars_sign": SIGNS[mars],
        "houses": houses,
        "flagged_references": flagged,
        "dosha_houses": dosha_houses,
        "cancellations": cancellations,
        "cancelled": !flagged.is_empty() && !cancellations.is_empty(),
        "rule": "Mars in houses 1, 2, 4, 7, 8 or 12 from Lagna, Moon or Venus. Cancellations are school-dependent and reported, not silently applied.",
    })
}

pub fn today_local() -> NaiveDate {
    Local::now().date_naive()
}

pub fn _unused(_b: Body, _h: HouseSystem) {}
