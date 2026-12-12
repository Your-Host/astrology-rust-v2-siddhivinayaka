//! KP (Krishnamurti Padhdhati) ruling planets and 4-level significators.

use serde_json::{json, Value};

use super::constants::*;
use super::core::*;

fn kp_sidereal(tropical: f64, ayan_kp: f64) -> f64 {
    (tropical - ayan_kp).rem_euclid(360.0)
}

pub fn kp_ruling_planets(
    asc_tropical: f64,
    moon_tropical: f64,
    ayan_kp: f64,
    kp_cusps: &[Value],
    day_lord: &str,
) -> Value {
    let kp_lagna = kp_sidereal(asc_tropical, ayan_kp);
    let kp_moon = kp_sidereal(moon_tropical, ayan_kp);
    let lagna_nak = nakshatra_info(kp_lagna);
    let moon_nak = nakshatra_info(kp_moon);

    let lagna_sub = kp_cusps
        .first()
        .and_then(|c| c.get("sub_lord"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let moon_sub = kp_sub_and_subsub(
        moon_nak["lord"].as_str().unwrap_or("Ketu"),
        moon_nak["deg_in_nak"].as_f64().unwrap_or(0.0),
    )
    .0;

    json!({
        "lagna_rasi_lord": SIGN_LORDS[(kp_lagna / 30.0).floor() as usize % 12],
        "lagna_nak_lord": lagna_nak["lord"],
        "lagna_sub_lord": lagna_sub,
        "moon_rasi_lord": SIGN_LORDS[(kp_moon / 30.0).floor() as usize % 12],
        "moon_nak_lord": moon_nak["lord"],
        "moon_sub_lord": moon_sub,
        "day_lord": day_lord,
    })
}

/// True KP 4-level house significators using Placidus cusps and KP ayanamsa.
pub fn kp_significators(planets: &Planets, ayan_kp: f64, kp_cusps: &[Value]) -> Value {
    let all_nine = ALL_NINE;

    let mut kp_lon: Vec<f64> = Vec::with_capacity(9);
    let mut planet_nak_lord: Vec<&str> = Vec::with_capacity(9);
    for &p in all_nine.iter() {
        let lon = kp_sidereal(planets[p].tropical, ayan_kp);
        kp_lon.push(lon);
        let idx = ((lon.rem_euclid(360.0)) / (360.0 / 27.0)).floor() as usize % 27;
        planet_nak_lord.push(NAKSHATRAS[idx].1);
    }

    let cusp_deg = |i: usize| -> f64 {
        kp_cusps
            .get(i % 12)
            .and_then(|c| c.get("degree"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .rem_euclid(360.0)
    };

    let mut house_occupants: Vec<Vec<&str>> = vec![Vec::new(); 13];
    for (pi, &p) in all_nine.iter().enumerate() {
        let plon = kp_lon[pi];
        let mut house = 1usize;
        for h in 1..=12usize {
            let beg = cusp_deg(h - 1);
            let end = cusp_deg(h % 12);
            let inside = if beg < end {
                beg <= plon && plon < end
            } else {
                plon >= beg || plon < end
            };
            if inside {
                house = h;
                break;
            }
        }
        house_occupants[house].push(p);
    }

    let join = |v: &[&str]| -> String {
        if v.is_empty() {
            "None".to_string()
        } else {
            v.join(", ")
        }
    };

    let mut out = Vec::with_capacity(12);
    for h in 1..=12usize {
        let h_owner = kp_cusps
            .get(h - 1)
            .and_then(|c| c.get("sign_lord"))
            .and_then(|v| v.as_str())
            .unwrap_or("Mars");
        let occupants = house_occupants[h].clone();

        let mut lvl1: Vec<&str> = Vec::new();
        for (pi, &p) in all_nine.iter().enumerate() {
            if occupants.contains(&planet_nak_lord[pi]) {
                lvl1.push(p);
            }
        }
        let lvl3: Vec<&str> = all_nine
            .iter()
            .enumerate()
            .filter(|(pi, _)| planet_nak_lord[*pi] == h_owner)
            .map(|(_, &p)| p)
            .collect();

        out.push(json!({
            "house": h,
            "lord": h_owner,
            "occupants": join(&occupants),
            "level1": join(&lvl1),
            "level2": join(&occupants),
            "level3": join(&lvl3),
            "level4": h_owner,
        }));
    }
    Value::Array(out)
}
