//! Shadbala and Bhavabala.

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use indexmap::IndexMap;
use serde_json::{json, Value};
use sweph::{Ayanamsha, Body, Flags};

use super::constants::*;
use super::core::*;

fn sun_sidereal_at(jd: f64) -> f64 {
    sweph::set_sidereal_mode(Ayanamsha::Lahiri);
    sweph::calc_with(jd, Body::Sun, Flags::SWISS | Flags::SIDEREAL)
        .map(|p| p.longitude.rem_euclid(360.0))
        .unwrap_or_else(|_| {
            let t = (jd - 2451545.0) / 36525.0;
            let l0 = (280.46646 + 36000.76983 * t + 0.0003032 * t * t).rem_euclid(360.0);
            let m = (357.52911 + 35999.05029 * t - 0.0001537 * t * t).rem_euclid(360.0) * DEG;
            let c = (1.914602 - 0.004817 * t) * m.sin()
                + (0.019993 - 0.000101 * t) * (2.0 * m).sin()
                + 0.000289 * (3.0 * m).sin();
            (l0 + c - ayan_lahiri(jd)).rem_euclid(360.0)
        })
}

pub fn mesha_sankranti_date(year: i32, tz_offset: f64) -> Option<NaiveDate> {
    let mut jd = julian_day(year, 4, 13, 0.0);
    for _ in 0..20 {
        let lon = sun_sidereal_at(jd);
        let diff = if lon < 180.0 { lon } else { lon - 360.0 };
        if diff.abs() < 1e-7 {
            break;
        }
        jd -= diff / 0.98564736;
    }
    let dt = jd_to_datetime(jd + tz_offset / 24.0);
    NaiveDate::from_ymd_opt(dt.year(), dt.month(), dt.day())
}

pub struct ShadbalaResult {
    pub shadbala: Value,
    pub bhavabala: Value,
    pub varshapati: String,
    pub masa_lord: String,
    pub day_lord: String,
    pub hora_lord: String,
}

#[allow(clippy::too_many_arguments)]
pub fn calculate_shadbala_and_bhavabala(
    planets: &Planets,
    lagna_sid: f64,
    chalit_cusps: &[Value],
    isht_hours: f64,
    day_duration_hours: f64,
    day_idx: usize,
    sun_sid: f64,
    birth_year: Option<i32>,
    tz_offset: f64,
) -> ShadbalaResult {
    let min_rupas = [
        ("Sun", 6.5),
        ("Moon", 6.0),
        ("Mars", 5.0),
        ("Mercury", 7.0),
        ("Jupiter", 6.5),
        ("Venus", 5.5),
        ("Saturn", 5.0),
    ];
    let naisargika = [
        ("Sun", 60.0),
        ("Moon", 51.43),
        ("Mars", 17.14),
        ("Mercury", 25.71),
        ("Jupiter", 34.29),
        ("Venus", 42.86),
        ("Saturn", 8.57),
    ];

    let is_day = 0.0 <= isht_hours && isht_hours < day_duration_hours;
    let day_lord = VARA_LORDS[day_idx];

    let chaldean_order = ["Sun", "Venus", "Mercury", "Moon", "Saturn", "Jupiter", "Mars"];
    let start_c_idx = chaldean_order.iter().position(|&x| x == day_lord).unwrap_or(0);
    let day_dur = day_duration_hours.clamp(0.5, 23.5);
    let night_dur = 24.0 - day_dur;
    let hora_index;
    if 0.0 <= isht_hours && isht_hours < day_dur {
        hora_index = ((isht_hours / day_dur) * 12.0).floor() as i64 % 12;
    } else {
        let night_hours = (isht_hours - day_dur).rem_euclid(24.0);
        hora_index = (12 + ((night_hours / night_dur.max(0.5)) * 12.0).floor() as i64) % 24;
    }
    let hora_lord = chaldean_order[((start_c_idx as i64 + hora_index) % 7) as usize];

    let sun_sign_idx = (sun_sid / 30.0).floor() as usize % 12;
    let masa_lord = SIGN_LORDS[sun_sign_idx];

    let y_val = birth_year.unwrap_or(2000);
    let year_lord_idx = match mesha_sankranti_date(y_val, tz_offset) {
        Some(d) => (d.weekday().num_days_from_sunday() as usize) % 7,
        None => ((y_val as usize * 3 + 1) % 7) as usize,
    };
    let varshapati = VARA_LORDS[year_lord_idx];

    let thri_ruler: &str;
    if is_day {
        let thri_part = ((isht_hours / day_duration_hours.max(0.1)) * 3.0).floor() as i32;
        thri_ruler = if thri_part == 0 {
            "Mercury"
        } else if thri_part == 1 {
            "Sun"
        } else {
            "Saturn"
        };
    } else {
        let night_hours = isht_hours - day_duration_hours;
        let thri_part = ((night_hours / (24.0 - day_duration_hours).max(0.1)) * 3.0).floor() as i32;
        thri_ruler = if thri_part == 0 {
            "Moon"
        } else if thri_part == 1 {
            "Venus"
        } else {
            "Mars"
        };
    }

    let (_tat, panchadha) = temporal_and_panchadha(planets);
    let saptavarga_keys = ["D1", "D2", "D3", "D7", "D9", "D12", "D30"];
    let moolatrikona = |p: &str| -> (usize, f64, f64) {
        match p {
            "Sun" => (4, 0.0, 20.0),
            "Moon" => (1, 3.0, 30.0),
            "Mars" => (0, 0.0, 12.0),
            "Mercury" => (5, 15.0, 20.0),
            "Jupiter" => (8, 0.0, 10.0),
            "Venus" => (6, 0.0, 15.0),
            "Saturn" => (10, 0.0, 20.0),
            _ => (0, 0.0, 0.0),
        }
    };

    let moon_illum = {
        let diff = (planets["Moon"].sidereal - planets["Sun"].sidereal).rem_euclid(360.0);
        if diff <= 180.0 {
            diff / 180.0
        } else {
            (360.0 - diff) / 180.0
        }
    };

    let merc_afflicted = {
        let lon = planets["Mercury"].sidereal;
        ["Sun", "Mars", "Saturn", "Rahu", "Ketu"].iter().any(|&mal| {
            let mut d = (planets[mal].sidereal - lon).abs();
            if d > 180.0 {
                d = 360.0 - d;
            }
            d <= 3.0
        })
    };

    let mut results: IndexMap<&str, Value> = IndexMap::new();

    for &p in SEVEN_PLANETS.iter() {
        let lon = planets[p].sidereal;
        let sign = (lon / 30.0).floor() as usize % 12;
        let d = lon % 30.0;
        let is_odd = sign % 2 == 0;

        let (deb_sign, deb_deg) = planet_debilitation(p);
        let deb_lon = deb_sign as f64 * 30.0 + deb_deg;
        let mut dist = (lon - deb_lon).abs();
        if dist > 180.0 {
            dist = 360.0 - dist;
        }
        let ochcha_bala = (dist / 180.0) * 60.0;

        let p_vargas = calculate_shodashvargas(lon);
        let mut saptavarga_pts = 0.0;
        let (mt_sign, mt_min, mt_max) = moolatrikona(p);
        for vk in saptavarga_keys {
            let v_sign = p_vargas[vk];
            let v_lord = SIGN_LORDS[v_sign];
            if vk == "D1" && v_sign == mt_sign && mt_min <= d && d <= mt_max {
                saptavarga_pts += 45.0;
            } else if v_lord == p {
                saptavarga_pts += 30.0;
            } else {
                let rel = panchadha[p]
                    .get(v_lord)
                    .and_then(|v| v.as_str())
                    .unwrap_or("Sama");
                if rel.contains("Adhi-Mitra") {
                    saptavarga_pts += 22.5;
                } else if rel.contains("Mitra") {
                    saptavarga_pts += 15.0;
                } else if rel.contains("Adhi-Shatru") {
                    saptavarga_pts += 1.875;
                } else if rel.contains("Shatru") {
                    saptavarga_pts += 3.75;
                } else {
                    saptavarga_pts += 7.5;
                }
            }
        }
        let saptavargaja_bala = saptavarga_pts;

        let d9_sign = p_vargas["D9"];
        let d9_is_odd = d9_sign % 2 == 0;
        let mut ojayugma = 0.0;
        if ["Sun", "Mars", "Jupiter", "Mercury", "Saturn"].contains(&p) {
            if is_odd {
                ojayugma += 15.0;
            }
            if d9_is_odd {
                ojayugma += 15.0;
            }
        } else {
            if !is_odd {
                ojayugma += 15.0;
            }
            if !d9_is_odd {
                ojayugma += 15.0;
            }
        }

        let lagna_sign = (lagna_sid / 30.0).floor() as usize % 12;
        let house_from_lagna = (sign + 12 - lagna_sign) % 12 + 1;
        let kendra = if [1, 4, 7, 10].contains(&house_from_lagna) {
            60.0
        } else if [2, 5, 8, 11].contains(&house_from_lagna) {
            30.0
        } else {
            15.0
        };

        let drek_part = (d / 10.0).floor() as usize;
        let drekkana = if ["Sun", "Mars", "Jupiter"].contains(&p) {
            if drek_part == 0 { 15.0 } else { 0.0 }
        } else if ["Mercury", "Saturn"].contains(&p) {
            if drek_part == 1 { 15.0 } else { 0.0 }
        } else if drek_part == 2 {
            15.0
        } else {
            0.0
        };

        let total_sthana_bala = ochcha_bala + saptavargaja_bala + ojayugma + kendra + drekkana;

        let dig_peak = match p {
            "Sun" | "Mars" => 10,
            "Jupiter" | "Mercury" => 1,
            "Venus" | "Moon" => 4,
            _ => 7,
        };
        let mut h_diff = (house_from_lagna as i32 - dig_peak).abs();
        if h_diff > 6 {
            h_diff = 12 - h_diff;
        }
        let dig_bala = 60.0 * (1.0 - h_diff as f64 / 6.0);

        let nathon = if ["Sun", "Jupiter", "Venus"].contains(&p) {
            if is_day { 60.0 } else { 0.0 }
        } else if ["Moon", "Mars", "Saturn"].contains(&p) {
            if !is_day { 60.0 } else { 0.0 }
        } else {
            60.0
        };

        let paksha = if ["Moon", "Jupiter", "Venus"].contains(&p) {
            60.0 * moon_illum
        } else if p == "Mercury" {
            if planets["Mercury"].is_combust {
                60.0 * (1.0 - moon_illum)
            } else {
                60.0 * moon_illum
            }
        } else {
            60.0 * (1.0 - moon_illum)
        };

        let thribhaga = if p == thri_ruler || p == "Jupiter" { 60.0 } else { 0.0 };
        let abda = if p == varshapati { 15.0 } else { 0.0 };
        let masa = if p == masa_lord { 30.0 } else { 0.0 };
        let vara = if p == day_lord { 45.0 } else { 0.0 };
        let hora = if p == hora_lord { 60.0 } else { 0.0 };

        let lon_trop = planets[p].tropical;
        let lat_ecl = planets[p].latitude * DEG;
        let eps_r = 23.44 * DEG;
        let sin_dec = lat_ecl.sin() * eps_r.cos()
            + lat_ecl.cos() * eps_r.sin() * (lon_trop * DEG).sin();
        let decl = sin_dec.clamp(-1.0, 1.0).asin() / DEG;
        let ayana = if ["Sun", "Mars", "Jupiter", "Venus"].contains(&p) {
            (24.0 + decl) / 48.0 * 60.0
        } else if ["Moon", "Saturn"].contains(&p) {
            (24.0 - decl) / 48.0 * 60.0
        } else {
            (24.0 + decl.abs()) / 48.0 * 60.0
        };

        let yuddha = 0.0;
        let total_kala_bala =
            nathon + paksha + thribhaga + abda + masa + vara + hora + ayana + yuddha;

        let chesta = if p == "Sun" {
            ayana
        } else if p == "Moon" {
            paksha
        } else if planets[p].is_retrograde {
            60.0
        } else {
            let mean = match p {
                "Mars" => 0.524,
                "Mercury" => 1.383,
                "Jupiter" => 0.083,
                "Venus" => 1.200,
                "Saturn" => 0.033,
                _ => 1.0,
            };
            let ratio = planets[p].speed.abs() / mean;
            (ratio * 30.0).clamp(10.0, 50.0)
        };

        let naisarg = naisargika.iter().find(|x| x.0 == p).map(|x| x.1).unwrap_or(0.0);

        let mut drik = 0.0;
        for &asp_p in SEVEN_PLANETS.iter() {
            if asp_p == p {
                continue;
            }
            let theta = (planets[asp_p].sidereal - lon).rem_euclid(360.0);
            let sep = if theta <= 180.0 { theta } else { 360.0 - theta };
            let mut val = 0.0;
            if (30.0..=60.0).contains(&sep) {
                val = (sep - 30.0) / 2.0;
            } else if sep > 60.0 && sep <= 90.0 {
                val = 15.0 + (sep - 60.0);
            } else if sep > 90.0 && sep <= 120.0 {
                val = 45.0 + (sep - 90.0) / 2.0;
            } else if sep > 120.0 && sep <= 150.0 {
                val = 60.0 - (sep - 120.0);
            } else if sep > 150.0 && sep <= 180.0 {
                val = 30.0 + (sep - 150.0);
            }

            if asp_p == "Mars" && ((theta - 270.0).abs() < 15.0 || (theta - 150.0).abs() < 15.0) {
                val = 60.0;
            } else if asp_p == "Jupiter"
                && ((theta - 120.0).abs() < 15.0 || (theta - 240.0).abs() < 15.0)
            {
                val = 60.0;
            } else if asp_p == "Saturn"
                && ((theta - 300.0).abs() < 15.0 || (theta - 90.0).abs() < 15.0)
            {
                val = 60.0;
            }

            let is_benefic = if asp_p == "Jupiter" || asp_p == "Venus" {
                true
            } else if asp_p == "Mercury" {
                !planets["Mercury"].is_combust && !merc_afflicted
            } else if asp_p == "Moon" {
                moon_illum >= 0.5
            } else {
                false
            };
            if is_benefic {
                drik += val / 4.0;
            } else {
                drik -= val / 4.0;
            }
        }

        let total_virupas =
            total_sthana_bala + dig_bala + total_kala_bala + chesta + naisarg + drik;
        let total_rupas = total_virupas / 60.0;
        let req = min_rupas.iter().find(|x| x.0 == p).map(|x| x.1).unwrap_or(1.0);
        let ratio = total_rupas / req;

        results.insert(
            p,
            json!({
                "planet": p,
                "ochcha_bala": round2(ochcha_bala),
                "saptavargaja_bala": round2(saptavargaja_bala),
                "ojayugma_bala": round2(ojayugma),
                "kendra_bala": round2(kendra),
                "drekkana_bala": round2(drekkana),
                "sthana_bala": round2(total_sthana_bala),
                "dig_bala": round2(dig_bala),
                "nathonnatha_bala": round2(nathon),
                "paksha_bala": round2(paksha),
                "thribhaga_bala": round2(thribhaga),
                "abda_bala": round2(abda),
                "masa_bala": round2(masa),
                "vara_bala": round2(vara),
                "hora_bala": round2(hora),
                "ayana_bala": round2(ayana),
                "yuddha_bala": round2(yuddha),
                "kala_bala": round2(total_kala_bala),
                "chesta_bala": round2(chesta),
                "naisargika_bala": round2(naisarg),
                "drik_bala": round2(drik),
                "total_virupas": round2(total_virupas),
                "total_rupas": round2(total_rupas),
                "min_requirement": req,
                "ratio": round2(ratio),
            }),
        );
    }

    let mut ranked: Vec<(&str, f64)> = results
        .iter()
        .map(|(p, v)| (*p, v["ratio"].as_f64().unwrap_or(0.0)))
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (rank, (p, _)) in ranked.iter().enumerate() {
        if let Some(v) = results.get_mut(*p) {
            v["relative_rank"] = json!(rank + 1);
        }
    }

    // Bhavabala
    let mut bhavas: Vec<Value> = Vec::new();
    for h in 1..=12usize {
        let house_mid = chalit_cusps[h - 1]["mid"].as_f64().unwrap_or(0.0);
        let h_sign = (house_mid / 30.0).floor() as usize % 12;
        let h_lord = SIGN_LORDS[h_sign];
        let bhavadhipati = results
            .get(h_lord)
            .and_then(|v| v["total_virupas"].as_f64())
            .unwrap_or(300.0);
        let bhavdig = if [1, 4, 7, 10].contains(&h) {
            60.0
        } else if [5, 9].contains(&h) {
            40.0
        } else if [2, 8, 11].contains(&h) {
            20.0
        } else {
            10.0
        };

        let cusp = &chalit_cusps[h - 1];
        let beg = cusp["begin"].as_f64().unwrap_or(0.0).rem_euclid(360.0);
        let end = cusp["end"].as_f64().unwrap_or(0.0).rem_euclid(360.0);
        let mut occupants: Vec<&str> = Vec::new();
        for &p in SEVEN_PLANETS.iter() {
            let plon = planets[p].sidereal.rem_euclid(360.0);
            let inside = if beg < end {
                beg <= plon && plon < end
            } else {
                plon >= beg || plon < end
            };
            if inside {
                occupants.push(p);
            }
        }
        let mut occupancy = 0.0;
        if occupants.contains(&"Jupiter") || occupants.contains(&"Mercury") {
            occupancy += 60.0;
        }
        if occupants
            .iter()
            .any(|&p| p == "Sun" || p == "Mars" || p == "Saturn")
        {
            occupancy -= 60.0;
        }

        let mut bhavdrishti = 0.0;
        for &asp_p in SEVEN_PLANETS.iter() {
            let theta = (planets[asp_p].sidereal - house_mid).rem_euclid(360.0);
            let sep = if theta <= 180.0 { theta } else { 360.0 - theta };
            let mut val: f64 = if (sep - 180.0).abs() < 15.0 {
                30.0
            } else if (sep - 120.0).abs() < 15.0 {
                15.0
            } else {
                0.0
            };
            if asp_p == "Mars" && ((theta - 270.0).abs() < 15.0 || (theta - 150.0).abs() < 15.0) {
                val = val.max(30.0);
            } else if asp_p == "Jupiter"
                && ((theta - 240.0).abs() < 15.0 || (theta - 120.0).abs() < 15.0)
            {
                val = val.max(15.0);
            } else if asp_p == "Saturn"
                && ((theta - 300.0).abs() < 15.0 || (theta - 90.0).abs() < 15.0)
            {
                val = val.max(15.0);
            }
            if asp_p == "Jupiter" || asp_p == "Venus" {
                bhavdrishti += val;
            } else if asp_p == "Mercury" {
                if !planets["Mercury"].is_combust && !merc_afflicted {
                    bhavdrishti += val;
                } else {
                    bhavdrishti -= val;
                }
            } else if asp_p == "Moon" {
                if moon_illum >= 0.5 {
                    bhavdrishti += val;
                } else {
                    bhavdrishti -= val;
                }
            } else {
                bhavdrishti -= val;
            }
        }

        let total_bhava = bhavadhipati + bhavdig + bhavdrishti + occupancy;
        bhavas.push(json!({
            "house": h,
            "sign": sign_short(h_sign),
            "lord": h_lord,
            "occupants": occupants,
            "bhavadhipati_bala": round2(bhavadhipati),
            "bhavdig_bala": round2(bhavdig),
            "bhavdrishti_bala": round2(bhavdrishti),
            "occupancy_bala": round2(occupancy),
            "total_virupas": round2(total_bhava),
            "total_rupas": round2(total_bhava / 60.0),
        }));
    }
    let mut bhav_order: Vec<(usize, f64)> = bhavas
        .iter()
        .enumerate()
        .map(|(i, v)| (i, v["total_virupas"].as_f64().unwrap_or(0.0)))
        .collect();
    bhav_order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (rank, (idx, _)) in bhav_order.iter().enumerate() {
        bhavas[*idx]["relative_rank"] = json!(rank + 1);
    }

    let mut sb = serde_json::Map::new();
    for (p, v) in results {
        sb.insert(p.to_string(), v);
    }

    ShadbalaResult {
        shadbala: Value::Object(sb),
        bhavabala: Value::Array(bhavas),
        varshapati: varshapati.to_string(),
        masa_lord: masa_lord.to_string(),
        day_lord: day_lord.to_string(),
        hora_lord: hora_lord.to_string(),
    }
}

pub fn _unused(_d: NaiveDateTime) {}
