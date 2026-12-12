//! Dasha systems: Vimshottari (incl. deep levels), Yogini, Char, Lal Kitab, Ashtottari.

use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde_json::{json, Value};

use super::constants::*;
use super::core::*;

fn dur_days(days: f64) -> Duration {
    // Match Python's `datetime.timedelta(days=days)` precision (microseconds).
    Duration::microseconds((days * 86_400_000_000.0).round() as i64)
}

fn parse_dmy(text: Option<&str>) -> Option<NaiveDate> {
    let t = text?;
    NaiveDate::parse_from_str(t, "%d-%b-%Y").ok()
}

pub fn calculate_vimshottari_dasha(moon_sid: f64, birth_date: NaiveDateTime) -> Value {
    let nak = nakshatra_info(moon_sid);
    let start_lord = nak["lord"].as_str().unwrap_or("Ketu").to_string();
    let start_idx = VIMSHOTTARI_LORDS
        .iter()
        .position(|&x| x == start_lord)
        .unwrap_or(0);

    let progress = nak["progress_pct"].as_f64().unwrap_or(0.0);
    let rem_fraction = 1.0 - progress / 100.0;
    let full_md_years = vimshottari_years(&start_lord);
    let balance_years = full_md_years * rem_fraction;
    let elapsed_md_years = full_md_years - balance_years;

    let mut bal_y = balance_years.floor() as i64;
    let mut bal_m = ((balance_years - bal_y as f64) * 12.0) as i64;
    let mut bal_d = (((balance_years - bal_y as f64) * 12.0 - bal_m as f64) * 30.4375).round() as i64;
    while bal_d >= 30 {
        bal_d -= 30;
        bal_m += 1;
    }
    while bal_m >= 12 {
        bal_m -= 12;
        bal_y += 1;
    }
    let balance_str = format!(
        "{} Years, {} Months, {} Days of {} Mahadasha remaining at birth",
        bal_y, bal_m, bal_d, start_lord
    );

    let mut current_md_start = birth_date - dur_days(elapsed_md_years * 365.25);
    let mut mahadashas = Vec::new();

    for i in 0..9 {
        let lord = VIMSHOTTARI_LORDS[(start_idx + i) % 9];
        let total_yrs = vimshottari_years(lord);
        let md_end_dt = current_md_start + dur_days(total_yrs * 365.25);

        let mut antardashas = Vec::new();
        let mut ad_curr_dt = current_md_start;
        let a_start_idx = VIMSHOTTARI_LORDS.iter().position(|&x| x == lord).unwrap_or(0);

        for j in 0..9 {
            let a_lord = VIMSHOTTARI_LORDS[(a_start_idx + j) % 9];
            let a_prop = (total_yrs * vimshottari_years(a_lord)) / 120.0;
            let ad_end_dt = ad_curr_dt + dur_days(a_prop * 365.25);

            let mut pratyantardashas = Vec::new();
            let mut pd_curr_dt = ad_curr_dt;
            let p_start_idx = VIMSHOTTARI_LORDS.iter().position(|&x| x == a_lord).unwrap_or(0);
            for k in 0..9 {
                let p_lord = VIMSHOTTARI_LORDS[(p_start_idx + k) % 9];
                let p_prop = a_prop * (vimshottari_years(p_lord) / 120.0);
                let pd_end_dt = pd_curr_dt + dur_days(p_prop * 365.25);
                if pd_end_dt >= birth_date {
                    pratyantardashas.push(json!({
                        "lord": p_lord,
                        "start": fmt_date(pd_curr_dt.max(birth_date)),
                        "end": fmt_date(pd_end_dt),
                    }));
                }
                pd_curr_dt = pd_end_dt;
            }

            if ad_end_dt >= birth_date {
                antardashas.push(json!({
                    "lord": a_lord,
                    "start": fmt_date(ad_curr_dt.max(birth_date)),
                    "end": fmt_date(ad_end_dt),
                    "pratyantardashas": pratyantardashas,
                }));
            }
            ad_curr_dt = ad_end_dt;
        }

        let effective_start = if i == 0 { birth_date } else { current_md_start };
        let duration_from_birth =
            (md_end_dt - effective_start).num_milliseconds() as f64 / 86_400_000.0 / 365.25;

        mahadashas.push(json!({
            "lord": lord,
            "start": fmt_date(effective_start),
            "end": fmt_date(md_end_dt),
            "years": round2(duration_from_birth),
            "total_years": total_yrs,
            "is_balance": i == 0,
            "antardashas": antardashas,
        }));
        current_md_start = md_end_dt;
    }

    json!({
        "balance": balance_str,
        "balance_years": round2(balance_years),
        "mahadashas": mahadashas,
    })
}

pub fn calculate_yogini_dasha(moon_sid: f64, birth_date: NaiveDateTime) -> Value {
    let nak = nakshatra_info(moon_sid);
    let nak_num = nak["nak_idx"].as_u64().unwrap_or(0) + 1;
    let r = ((nak_num as i64 + 3) % 8) as usize;
    let yog_idx = if r == 0 { 7 } else { r - 1 };

    let progress = nak["progress_pct"].as_f64().unwrap_or(0.0);
    let rem_fraction = 1.0 - progress / 100.0;
    let full_yrs = YOGINI_YEARS[yog_idx] as f64;
    let elapsed_days = full_yrs * (1.0 - rem_fraction) * 365.25;

    let cycle_start_dt = birth_date - dur_days(elapsed_days);
    let mut current_dt = cycle_start_dt;
    let mut periods = Vec::new();
    let mut seq = 0usize;

    while (current_dt - birth_date).num_milliseconds() as f64 / 86_400_000.0 < 95.0 * 365.25 {
        let idx = (yog_idx + seq) % 8;
        let name = YOGINI_NAMES[idx];
        let lord = YOGINI_LORDS[idx];
        let total_yrs = YOGINI_YEARS[idx] as f64;
        let period_start = current_dt;
        let end_dt = current_dt + dur_days(total_yrs * 365.25);

        let mut subs = Vec::new();
        let mut s_dt = period_start;
        for j in 0..8 {
            let s_idx = (idx + j) % 8;
            let s_prop = (total_yrs * YOGINI_YEARS[s_idx] as f64) / 36.0;
            let s_end = s_dt + dur_days(s_prop * 365.25);
            if s_end >= birth_date {
                subs.push(json!({
                    "name": YOGINI_NAMES[s_idx],
                    "lord": YOGINI_LORDS[s_idx],
                    "start": fmt_date(s_dt.max(birth_date)),
                    "end": fmt_date(s_end),
                }));
            }
            s_dt = s_end;
        }

        if end_dt >= birth_date {
            let eff_start = if seq == 0 { birth_date } else { period_start };
            let shown_yrs =
                (end_dt - eff_start).num_milliseconds() as f64 / 86_400_000.0 / 365.25;
            periods.push(json!({
                "name": name,
                "lord": lord,
                "years": round2(shown_yrs),
                "total_years": total_yrs,
                "is_balance": seq == 0,
                "start": fmt_date(eff_start),
                "end": fmt_date(end_dt),
                "sub_periods": subs,
            }));
        }
        current_dt = end_dt;
        seq += 1;
        if seq > 40 {
            break;
        }
    }
    Value::Array(periods)
}

pub fn calculate_char_dasha(
    lagna_sid: f64,
    birth_date: NaiveDateTime,
    planets: &Planets,
) -> Value {
    let lagna_sign = (lagna_sid / 30.0).floor() as usize % 12;
    let ninth_sign = (lagna_sign + 8) % 12;
    let savya_signs = [0usize, 1, 2, 6, 7, 8];
    let is_direct = savya_signs.contains(&ninth_sign);

    let order: Vec<usize> = if is_direct {
        (0..12).map(|i| (lagna_sign + i) % 12).collect()
    } else {
        (0..12)
            .map(|i| (lagna_sign + 12 - i) % 12)
            .collect()
    };

    let mut sign_years = [0i64; 12];
    for s in 0..12usize {
        let s_lord = SIGN_LORDS[s];
        let lord_sign = if s == 7 {
            let m_s = (planets["Mars"].sidereal / 30.0).floor() as usize % 12;
            let k_s = (planets["Ketu"].sidereal / 30.0).floor() as usize % 12;
            if m_s == 7 && k_s != 7 { k_s } else { m_s }
        } else if s == 10 {
            let sat_s = (planets["Saturn"].sidereal / 30.0).floor() as usize % 12;
            let rah_s = (planets["Rahu"].sidereal / 30.0).floor() as usize % 12;
            if sat_s == 10 && rah_s != 10 { rah_s } else { sat_s }
        } else {
            (planets[s_lord].sidereal / 30.0).floor() as usize % 12
        };
        let cnt = if savya_signs.contains(&s) {
            ((lord_sign + 12 - s) % 12) + 1
        } else {
            ((s + 12 - lord_sign) % 12) + 1
        };
        sign_years[s] = if cnt == 1 { 12 } else { (cnt - 1) as i64 };
    }
    let total_char_years: i64 = sign_years.iter().sum();

    let mut periods = Vec::new();
    let mut current_dt = birth_date;
    for &sign in order.iter() {
        let duration_years = sign_years[sign];
        let end_dt = current_dt + dur_days(duration_years as f64 * 365.25);

        let mut subs: Vec<Value> = Vec::new();
        let mut sub_dt = current_dt;
        let sub_order: Vec<usize> = if is_direct {
            (0..12).map(|i| (sign + i) % 12).collect()
        } else {
            (0..12).map(|i| (sign + 12 - i) % 12).collect()
        };
        for sub_s in sub_order {
            let sub_days = (duration_years as f64 * 365.25)
                * (sign_years[sub_s] as f64 / total_char_years as f64);
            let sub_end = sub_dt + dur_days(sub_days);
            subs.push(json!({
                "sign": sign_short(sub_s),
                "start": fmt_date(sub_dt),
                "end": fmt_date(sub_end),
            }));
            sub_dt = sub_end;
        }
        if !subs.is_empty() {
            subs[0]["start"] = json!(fmt_date(current_dt));
            let last = subs.len() - 1;
            subs[last]["end"] = json!(fmt_date(end_dt));
        }

        periods.push(json!({
            "sign": sign_short(sign),
            "years": duration_years,
            "start": fmt_date(current_dt),
            "end": fmt_date(end_dt),
            "antardashas": subs,
        }));
        current_dt = end_dt;
    }
    Value::Array(periods)
}

pub fn calculate_lal_kitab_dasha(birth_date: NaiveDateTime) -> Value {
    let lk_order = [
        ("Jupiter", 6),
        ("Sun", 2),
        ("Moon", 1),
        ("Venus", 3),
        ("Mars", 6),
        ("Mercury", 2),
        ("Saturn", 6),
        ("Rahu", 6),
        ("Ketu", 3),
    ];
    let mut out = Vec::new();
    let mut current_dt = birth_date;
    for cycle in 0..2 {
        for (planet, yrs) in lk_order {
            let end_dt = current_dt + dur_days(yrs as f64 * 365.25);
            out.push(json!({
                "planet": planet,
                "years": yrs,
                "cycle": cycle + 1,
                "start": fmt_date(current_dt),
                "end": fmt_date(end_dt),
            }));
            current_dt = end_dt;
        }
    }
    Value::Array(out)
}

fn expand_sub_periods(
    lord: &str,
    start: NaiveDate,
    end: NaiveDate,
    as_of: NaiveDate,
) -> (Vec<Value>, Value) {
    let total_days = (end - start).num_days() as f64;
    let total_days = if total_days == 0.0 { 1.0 } else { total_days };
    let idx = VIMSHOTTARI_LORDS.iter().position(|&x| x == lord).unwrap_or(0);
    let mut rows = Vec::new();
    let mut cur = start;
    for i in 0..VIMSHOTTARI_LORDS.len() {
        let l = VIMSHOTTARI_LORDS[(idx + i) % 9];
        let dur = total_days * (vimshottari_years(l) / 120.0);
        let nxt = cur + dur_days(dur);
        rows.push(json!({
            "lord": l,
            "start": cur.format("%Y-%m-%d").to_string(),
            "end": nxt.format("%Y-%m-%d").to_string(),
            "days": round4(dur),
        }));
        cur = nxt;
    }
    let mut current = rows.last().cloned().unwrap_or(json!({}));
    for r in &rows {
        let s = NaiveDate::parse_from_str(r["start"].as_str().unwrap_or(""), "%Y-%m-%d").ok();
        let e = NaiveDate::parse_from_str(r["end"].as_str().unwrap_or(""), "%Y-%m-%d").ok();
        if let (Some(s), Some(e)) = (s, e) {
            if s <= as_of && as_of <= e {
                current = r.clone();
                break;
            }
        }
    }
    (rows, current)
}

pub fn calculate_vimshottari_deep(vimshottari: &Value, as_of: NaiveDate) -> Value {
    let find = |nodes: &[Value]| -> Option<(Value, NaiveDate, NaiveDate)> {
        for node in nodes {
            let s = parse_dmy(node.get("start").and_then(|v| v.as_str()));
            let e = parse_dmy(node.get("end").and_then(|v| v.as_str()));
            if let (Some(s), Some(e)) = (s, e) {
                if s <= as_of && as_of <= e {
                    return Some((node.clone(), s, e));
                }
            }
        }
        None
    };

    let mds = vimshottari.get("mahadashas").and_then(|v| v.as_array());
    let (md, _, _) = match mds.and_then(|a| find(a)) {
        Some(x) => x,
        None => return Value::Null,
    };
    let ads = md.get("antardashas").and_then(|v| v.as_array());
    let (ad, _, _) = match ads.and_then(|a| find(a)) {
        Some(x) => x,
        None => return Value::Null,
    };
    let pds = ad.get("pratyantardashas").and_then(|v| v.as_array());
    let (pd, pd_start, pd_end) = match pds.and_then(|a| find(a)) {
        Some(x) => x,
        None => return Value::Null,
    };

    let pd_lord = pd["lord"].as_str().unwrap_or("Ketu");
    let (sook_rows, sook) = expand_sub_periods(pd_lord, pd_start, pd_end, as_of);
    let sook_start = NaiveDate::parse_from_str(sook["start"].as_str().unwrap_or(""), "%Y-%m-%d")
        .unwrap_or(pd_start);
    let sook_end = NaiveDate::parse_from_str(sook["end"].as_str().unwrap_or(""), "%Y-%m-%d")
        .unwrap_or(pd_end);
    let (prana_rows, prana) = expand_sub_periods(
        sook["lord"].as_str().unwrap_or("Ketu"),
        sook_start,
        sook_end,
        as_of,
    );

    json!({
        "as_of": as_of.format("%Y-%m-%d").to_string(),
        "chain": {
            "mahadasha": md["lord"],
            "antardasha": ad["lord"],
            "pratyantardasha": pd["lord"],
            "sookshma": sook["lord"],
            "prana": prana["lord"],
        },
        "pratyantar_window": {"start": pd["start"], "end": pd["end"]},
        "sookshma": sook_rows,
        "prana": prana_rows,
        "note": "Sookshma and Prana are proportional 9-fold divisions of the pratyantardasha and sookshma respectively (120-year cycle).",
    })
}

pub fn calculate_ashtottari_dasha(
    moon_sid: f64,
    birth_date: NaiveDateTime,
    lagna_sid: Option<f64>,
    planets: Option<&Planets>,
) -> Value {
    let nak_span = 360.0 / 27.0;
    let nak_idx = ((moon_sid / nak_span).floor() as i64).rem_euclid(27) as usize;
    let frac_in_nak = (moon_sid % nak_span) / nak_span;
    let rel = (nak_idx + 27 - 5) % 27;

    let mut group_lord = "Sun";
    let mut position = 0.0;
    for (offset, count, lord) in ASHTOTTARI_GROUPS {
        if offset <= rel && rel < offset + count {
            group_lord = lord;
            position = ((rel - offset) as f64 + frac_in_nak) / count as f64;
            break;
        }
    }

    let years = ashtottari_years(group_lord);
    let elapsed = years * position;
    let balance = years - elapsed;
    let start = birth_date - dur_days(elapsed * 365.25);

    let seq_start = ASHTOTTARI_ORDER.iter().position(|&x| x == group_lord).unwrap_or(0);
    let mut mahadashas = Vec::new();
    let mut cur = start;
    for i in 0..8 {
        let lord = ASHTOTTARI_ORDER[(seq_start + i) % 8];
        let total = ashtottari_years(lord);
        let end = cur + dur_days(total * 365.25);
        let mut ads = Vec::new();
        let mut ad_start = cur;
        let ad_seq = ASHTOTTARI_ORDER.iter().position(|&x| x == lord).unwrap_or(0);
        for j in 0..8 {
            let ad_lord = ASHTOTTARI_ORDER[(ad_seq + j) % 8];
            let ad_years = total * ashtottari_years(ad_lord) / 108.0;
            let ad_end = ad_start + dur_days(ad_years * 365.25);
            ads.push(json!({
                "lord": ad_lord,
                "start": fmt_date(ad_start),
                "end": fmt_date(ad_end),
                "years": round4(ad_years),
            }));
            ad_start = ad_end;
        }
        mahadashas.push(json!({
            "lord": lord,
            "start": fmt_date(cur),
            "end": fmt_date(end),
            "years": total,
            "is_balance": i == 0,
            "antardashas": ads,
        }));
        cur = end;
    }

    let mut applicability = Value::Null;
    if let (Some(lagna_sid), Some(planets)) = (lagna_sid, planets) {
        let lagna_sign = (lagna_sid / 30.0).floor() as usize % 12;
        let lagna_lord = SIGN_LORDS[lagna_sign];
        let lord_sign = (planets[lagna_lord].sidereal / 30.0).floor() as usize % 12;
        let rahu_sign = (planets["Rahu"].sidereal / 30.0).floor() as usize % 12;
        let h = (rahu_sign + 12 - lord_sign) % 12 + 1;
        let applies = [1, 4, 5, 7, 9, 10].contains(&h) && rahu_sign != lagna_sign;
        applicability = json!({
            "applies": applies,
            "rahu_house_from_lagna_lord": h,
            "rule": "Classically used when Rahu is in a kendra (1,4,7,10) or kona (5,9) from the Lagna lord, and not in the Lagna itself.",
        });
    }

    json!({
        "balance": format!("{:.4} years of {} remaining at birth", balance, group_lord),
        "balance_years": round4(balance),
        "group_lord": group_lord,
        "moon_nakshatra_number": nak_idx + 1,
        "applicability": applicability,
        "mahadashas": mahadashas,
        "note": "Ardradi scheme over 27 nakshatras (Sun 4, Moon 3, Mars 4, Mercury 3, Saturn 3, Jupiter 3, Rahu 4, Venus 3). Abhijit-inclusive variants exist.",
    })
}
