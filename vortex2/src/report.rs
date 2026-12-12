//! Server-side Markdown report generator.
//!
//! Faithful port of `md_report.py`, which mirrors the browser's
//! `buildExportText()` so a report downloaded through the API matches the
//! "Download .md" button in the UI.

use serde_json::{Map, Value};

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const VARGAS: [&str; 16] = [
    "D1", "D2", "D3", "D4", "D7", "D9", "D10", "D12", "D16", "D20", "D24", "D27", "D30", "D40",
    "D45", "D60",
];

const ZODIAC: [&str; 12] = [
    "Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius",
    "Capricorn", "Aquarius", "Pisces",
];

const AI_INSTRUCTIONS: &str = "### Instructions for Analysis & Interpretation

1. **Wait for All Files Before Interpreting:**
   Analyze the charts and numbers provided in this message and store them in your working memory, but **do not output your reading yet**. I will upload additional files and data in my next message(s). Only reply with a brief confirmation that you have processed this batch. Once I confirm all files are uploaded, merge and cross-reference everything into one unified analysis.

2. **No Context or Personalization:**
   Do not use any outside chat history or pre-existing personalization. Do not ask me about my current life situation, career, or relationships—you must deduce everything happening in my life strictly from the charts and numbers yourself.

3. **Original Synthesis Only:**
   Do not use generic, copy-pasted textbook or eBook definitions. Synthesize the planetary placements, aspects, and numerological patterns simultaneously to form your own deep, direct interpretation.

4. **Comprehensive Scope & Luck Meter (0–100%):**
   When generating the final reading, cover every aspect of my life from minor daily dynamics to major life themes. For each area:
   * Identify the specific activities, events, or phases that are likely happening right now.
   * Assign a **Luck & Success Meter (out of 100%)** to rate how well each specific activity and life aspect is currently going.";

static NULL: Value = Value::Null;

fn g<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&NULL)
}

// ---------------------------------------------------------------------------
// Value formatting (mirrors the frontend `expVal()` helper)
// ---------------------------------------------------------------------------

fn py_float_repr(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".to_string()
        } else if x > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    if x == 0.0 {
        return if x.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let a = x.abs();
    if a >= 1e-4 && a < 1e16 {
        let mut s = format!("{}", x);
        if !s.contains('.') && !s.contains('e') && !s.contains('E') {
            s.push_str(".0");
        }
        s
    } else {
        let e = format!("{:e}", x); // e.g. "1.5e-5"
        match e.split_once('e') {
            Some((mant, exp)) => {
                let exp_num: i32 = exp.parse().unwrap_or(0);
                format!("{}e{}{:02}", mant, if exp_num < 0 { "-" } else { "+" }, exp_num.abs())
            }
            None => e,
        }
    }
}

fn number_repr(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    let f = n.as_f64().unwrap_or(f64::NAN);
    if !f.is_finite() {
        return "-".to_string();
    }
    if f == f.trunc() && f.abs() < 1e16 {
        return format!("{}", f as i64);
    }
    py_float_repr(f)
}

fn py_str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".to_string(),
        Value::Bool(b) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Value::Number(n) => number_repr(n),
        Value::String(s) => py_str_repr(s),
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(py_repr).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, val)| format!("{}: {}", py_str_repr(k), py_repr(val)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Mirror of `md_report.ev(value)` / frontend `expVal()`.
fn ev(v: &Value) -> String {
    match v {
        Value::Null => "-".to_string(),
        Value::String(s) => {
            if s.is_empty() {
                "-".to_string()
            } else {
                s.clone()
            }
        }
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(n) => number_repr(n),
        other => py_repr(other),
    }
}

fn fmt_exp_date(iso: &str) -> String {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() != 3 {
        return iso.to_string();
    }
    let year = parts[0].trim().parse::<i64>();
    let month = parts[1].trim().parse::<i64>();
    let day = parts[2].trim().parse::<i64>();
    match (year, month, day) {
        (Ok(y), Ok(m), Ok(d)) if (1..=12).contains(&m) => {
            format!("{:02}-{}-{}", d, MONTHS_SHORT[(m - 1) as usize], y)
        }
        _ => iso.to_string(),
    }
}

fn fmt_exp_time(t: &str) -> String {
    let text = t.trim();
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() < 2 {
        return if text.is_empty() {
            "-".to_string()
        } else {
            text.to_string()
        };
    }
    let hour = match parts[0].trim().parse::<i64>() {
        Ok(h) => h,
        Err(_) => {
            return if text.is_empty() {
                "-".to_string()
            } else {
                text.to_string()
            }
        }
    };
    let ampm = if hour >= 12 { "PM" } else { "AM" };
    let mut hour = hour % 12;
    if hour == 0 {
        hour = 12;
    }
    format!("{:02}:{} {}", hour, parts[1], ampm)
}

fn norm360(lon: f64) -> f64 {
    ((lon % 360.0) + 360.0) % 360.0
}

fn sign_of(lon: f64) -> usize {
    (norm360(lon) / 30.0).floor() as i64 as usize % 12
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(false),
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
    }
}

fn str_or(v: &Value, fallback: &str) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => fallback.to_string(),
        other => py_repr(other),
    }
}

fn join_list(v: &Value, sep: &str) -> String {
    match v {
        Value::Array(a) => a.iter().map(ev).collect::<Vec<_>>().join(sep),
        Value::Null => String::new(),
        other => ev(other),
    }
}

fn short(text: &str) -> String {
    let first = text.split(' ').next().unwrap_or("-");
    first.chars().take(3).collect()
}

/// Port of `md_report.build_export_text(profile, data)`.
pub fn build_export_text(profile: &Value, data: &Value) -> String {
    let d = data;
    let b = g(d, "birth_details");
    let p = g(d, "panchanga");
    let tithi = g(p, "tithi");
    let yoga = g(p, "yoga");
    let karana = g(p, "karana");
    let vara = g(p, "vara");

    let name = str_or(g(profile, "name"), "-");
    let date_raw = match g(profile, "date") {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => py_repr(other),
    };
    let time_raw = match g(profile, "time") {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => py_repr(other),
    };
    let gender = str_or(g(profile, "gender"), "Male");
    let city = str_or(g(profile, "city"), "-");
    let lat = str_or(g(profile, "latitude"), "-");
    let lon = str_or(g(profile, "longitude"), "-");
    let tz = if g(profile, "timezone").is_null() {
        g(profile, "tz_offset")
    } else {
        g(profile, "timezone")
    };
    let tz_text = match tz {
        Value::Null => "5.5".to_string(),
        _ => {
            let sign = match tz.as_f64() {
                Some(x) if x >= 0.0 => "+",
                _ => "",
            };
            format!("{}{}", sign, ev(tz))
        }
    };

    let mut l: Vec<String> = Vec::new();
    l.push("### Birth Details".to_string());
    l.push(format!("* Name: {}", name));
    l.push(format!("* Date of Birth: {}", fmt_exp_date(&date_raw)));
    l.push(format!("* Time of Birth: {}", fmt_exp_time(&time_raw)));
    l.push(format!("* Gender: {}", gender));
    l.push(format!(
        "* Location of Birth: {} (Lat {}, Lon {}, UTC{})",
        city, lat, lon, tz_text
    ));
    l.push(String::new());
    l.push("---".to_string());
    l.push(String::new());
    l.push(AI_INSTRUCTIONS.to_string());
    l.push(String::new());
    l.push("---".to_string());
    l.push(String::new());
    l.push("### Kundali Data (complete calculation dump from Jyotishya Siddhanta)".to_string());
    l.push(String::new());
    l.push(format!(
        "**Lagna (Ascendant):** {} {} | Lord: {} | Nakshatra: {} ({})",
        ev(g(b, "lagna_sign")),
        ev(g(b, "lagna_dms")),
        ev(g(b, "lagna_lord")),
        ev(g(b, "lagna_nakshatra")),
        ev(g(b, "lagna_nak_lord"))
    ));
    l.push(format!(
        "**Moon Sign (Rashi):** {} | Lord: {} | Nakshatra: {} ({})",
        ev(g(b, "rasi_name")),
        ev(g(b, "rasi_lord")),
        ev(g(b, "moon_nakshatra")),
        ev(g(b, "moon_nak_lord"))
    ));
    l.push(format!(
        "**Sun Sign:** Indian {} | Western {}",
        ev(g(b, "sun_sign_indian")),
        ev(g(b, "sun_sign_western"))
    ));
    l.push(format!(
        "**Ayanamsa:** Lahiri mean {} | Lahiri true {} | KP {} | Julian Day {} | Sidereal Time {} | Obliquity {}",
        ev(g(b, "ayanamsa_lahiri")),
        ev(g(b, "ayanamsa_lahiri_true")),
        ev(g(b, "ayanamsa_kp")),
        ev(g(b, "julian_day")),
        ev(g(b, "sidereal_time")),
        ev(g(b, "obliquity"))
    ));
    l.push(String::new());
    l.push("#### Panchanga".to_string());
    l.push(format!(
        "* Tithi: {} ({}, {}% elapsed)",
        ev(g(tithi, "name")),
        ev(g(tithi, "paksha")),
        ev(g(tithi, "pct"))
    ));
    l.push(format!(
        "* Yoga: {} (#{}, {}%) | Karana: {} | Vara: {} (Lord {})",
        ev(g(yoga, "name")),
        ev(g(yoga, "index")),
        ev(g(yoga, "pct")),
        ev(g(karana, "name")),
        ev(g(vara, "name")),
        ev(g(vara, "lord"))
    ));
    l.push(format!(
        "* Sunrise: {} | Sunset: {} | Day: {} | Night: {}",
        ev(g(p, "sunrise")),
        ev(g(p, "sunset")),
        ev(g(p, "day_duration")),
        ev(g(p, "night_duration"))
    ));
    l.push(format!(
        "* Ishtkaal: {} | LMT: {} | GMT: {}",
        ev(g(p, "ishtkaal")),
        ev(g(p, "lmt")),
        ev(g(p, "gmt"))
    ));

    let av = g(d, "avkahada");
    l.push(String::new());
    l.push("#### Avkahada".to_string());
    l.push(format!(
        "* Varna: {} | Vashya: {} | Yoni: {} | Gana: {} | Nadi: {} | Tatva: {} | Paya: {} | Varna Lord: {}",
        ev(g(av, "varna")),
        ev(g(av, "vashya")),
        ev(g(av, "yoni")),
        ev(g(av, "gana")),
        ev(g(av, "nadi")),
        ev(g(av, "tatva")),
        ev(g(av, "paya")),
        ev(g(av, "varna_lord"))
    ));

    let gh = g(d, "ghatak");
    l.push(String::new());
    l.push("#### Ghatak Chakra".to_string());
    l.push(format!(
        "* Bad Day: {} | Month: {} | Tithi: {} | Nakshatra: {} | Prahar: {} | Rasi: {} | Lagna: {} | Yoga: {} | Karan: {} | Planets: {}",
        ev(g(gh, "bad_day")),
        ev(g(gh, "bad_month")),
        ev(g(gh, "bad_tithi")),
        ev(g(gh, "bad_nak")),
        ev(g(gh, "bad_prahar")),
        ev(g(gh, "bad_rasi")),
        ev(g(gh, "bad_lagna")),
        ev(g(gh, "bad_yoga")),
        ev(g(gh, "bad_karan")),
        ev(g(gh, "bad_planets"))
    ));

    l.push(String::new());
    l.push("#### Planetary Positions".to_string());
    if let Some(arr) = g(d, "planets_summary").as_array() {
        for pl in arr {
            let mut flags: Vec<&str> = Vec::new();
            if g(pl, "is_retrograde").as_bool().unwrap_or(false) {
                flags.push("Retrograde");
            } else {
                flags.push("Direct");
            }
            if g(pl, "is_combust").as_bool().unwrap_or(false) {
                flags.push("Combust");
            }
            let st = flags.join(", ");
            l.push(format!(
                "* {}: {} {} | House {} | {} Pada {} ({}) | Speed {}/day | {}",
                ev(g(pl, "name")),
                ev(g(pl, "sign")),
                ev(g(pl, "degree_str")),
                ev(g(pl, "house")),
                ev(g(pl, "nakshatra")),
                ev(g(pl, "pada")),
                ev(g(pl, "nak_lord")),
                ev(g(pl, "speed")),
                st
            ));
        }
    }

    l.push(String::new());
    l.push("#### Chalit Cusps (Bhava Arambha | Madhya | Anta)".to_string());
    if let Some(arr) = g(d, "chalit_cusps").as_array() {
        for c in arr {
            l.push(format!(
                "* Bhava {} ({}): {} | {} | {}",
                ev(g(c, "house")),
                ev(g(c, "sign")),
                ev(g(c, "begin_str")),
                ev(g(c, "mid_str")),
                ev(g(c, "end_str"))
            ));
        }
    }

    l.push(String::new());
    l.push("#### Shadbala (Total Rupas | Ratio | Rank)".to_string());
    for pl in [
        "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
    ] {
        let r = g(g(d, "shadbala"), pl);
        if !r.is_null() {
            l.push(format!(
                "* {}: {} rupas ({} virupas) | Sthana {} | Kala {} | Ratio {} (min {}) | Rank #{}",
                pl,
                ev(g(r, "total_rupas")),
                ev(g(r, "total_virupas")),
                ev(g(r, "sthana_bala")),
                ev(g(r, "kala_bala")),
                ev(g(r, "ratio")),
                ev(g(r, "min_requirement")),
                ev(g(r, "relative_rank"))
            ));
        }
    }

    l.push(String::new());
    l.push("#### Bhavabala (House Strengths)".to_string());
    if let Some(arr) = g(d, "bhavabala").as_array() {
        for bh in arr {
            l.push(format!(
                "* House {} ({}, Lord {}): {} rupas | Rank #{}",
                ev(g(bh, "house")),
                ev(g(bh, "sign")),
                ev(g(bh, "lord")),
                ev(g(bh, "total_rupas")),
                ev(g(bh, "relative_rank"))
            ));
        }
    }

    let ashtak = g(d, "ashtakvarga");
    let sav = g(ashtak, "sav");
    l.push(String::new());
    l.push("#### Ashtakvarga (SAV per sign, Aries to Pisces)".to_string());
    let sav_total: f64 = match sav {
        Value::Array(a) => a.iter().filter_map(|x| x.as_f64()).sum(),
        _ => 0.0,
    };
    let sav_join = match sav {
        Value::Array(a) => a.iter().map(ev).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    };
    l.push(format!("* SAV: {} | Total {}", sav_join, ev(&Value::from(sav_total))));
    if let Value::Object(bav) = g(ashtak, "bav") {
        for (pl, row) in bav {
            let total: f64 = match row {
                Value::Array(a) => a.iter().filter_map(|x| x.as_f64()).sum(),
                _ => 0.0,
            };
            let row_join = match row {
                Value::Array(a) => a.iter().map(ev).collect::<Vec<_>>().join(", "),
                _ => String::new(),
            };
            l.push(format!(
                "* BAV {}: {} | Total {}",
                pl,
                row_join,
                ev(&Value::from(total))
            ));
        }
    }

    let aspects = g(d, "aspects");
    l.push(String::new());
    l.push("#### Planetary Aspects (Western)".to_string());
    if let Some(arr) = g(aspects, "planetary_aspects").as_array() {
        for a in arr {
            l.push(format!(
                "* {} - {}: {} | Orb {} | Weight {}% | {}",
                ev(g(a, "planet1")),
                ev(g(a, "planet2")),
                ev(g(a, "aspect")),
                ev(g(a, "orb")),
                ev(g(a, "weight")),
                ev(g(a, "nature"))
            ));
        }
    }
    l.push("#### Vedic Graha Drishti".to_string());
    if let Some(arr) = g(aspects, "vedic_aspects").as_array() {
        for a in arr {
            l.push(format!(
                "* {} -> {}: {} (sep {}\u{00b0})",
                ev(g(a, "planet1")),
                ev(g(a, "planet2")),
                ev(g(a, "aspect")),
                ev(g(a, "actual_diff"))
            ));
        }
    }
    l.push("#### Chalit Cusp Aspects".to_string());
    if let Some(arr) = g(aspects, "chalit_aspects").as_array() {
        for a in arr {
            l.push(format!(
                "* House {} - {}: {} | Orb {} | Weight {}%",
                ev(g(a, "house")),
                ev(g(a, "planet")),
                ev(g(a, "aspect")),
                ev(g(a, "orb")),
                ev(g(a, "weight"))
            ));
        }
    }
    l.push("#### KP Cusp Aspects".to_string());
    if let Some(arr) = g(aspects, "kp_aspects").as_array() {
        for a in arr {
            l.push(format!(
                "* Cusp {} - {}: {} | Orb {} | Weight {}%",
                ev(g(a, "cusp")),
                ev(g(a, "planet")),
                ev(g(a, "aspect")),
                ev(g(a, "orb")),
                ev(g(a, "weight"))
            ));
        }
    }

    let v = g(d, "vimshottari");
    l.push(String::new());
    l.push("#### Vimshottari Dasha".to_string());
    l.push(format!("* Balance at birth: {}", ev(g(v, "balance"))));
    if let Some(mds) = g(v, "mahadashas").as_array() {
        for m in mds {
            let tot = if !g(m, "total_years").is_null() {
                g(m, "total_years")
            } else {
                g(m, "years")
            };
            let lbl = if g(m, "is_balance").as_bool().unwrap_or(false) {
                format!("{} yrs total, {} remaining", ev(tot), ev(g(m, "years")))
            } else {
                format!("{} yrs", ev(g(m, "years")))
            };
            l.push(format!(
                "* {} Mahadasha ({}): {} to {}",
                ev(g(m, "lord")),
                lbl,
                ev(g(m, "start")),
                ev(g(m, "end"))
            ));
            if let Some(ads) = g(m, "antardashas").as_array() {
                for a in ads {
                    let pds = match g(a, "pratyantardashas").as_array() {
                        Some(pd) => pd
                            .iter()
                            .map(|x| {
                                format!(
                                    "{} ({} to {})",
                                    ev(g(x, "lord")),
                                    ev(g(x, "start")),
                                    ev(g(x, "end"))
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("; "),
                        None => String::new(),
                    };
                    l.push(format!(
                        "  - {}-{}: {} to {}{}",
                        ev(g(m, "lord")),
                        ev(g(a, "lord")),
                        ev(g(a, "start")),
                        ev(g(a, "end")),
                        if pds.is_empty() {
                            String::new()
                        } else {
                            format!(" | Pratyantar: {}", pds)
                        }
                    ));
                }
            }
        }
    }

    l.push(String::new());
    l.push("#### Yogini Dasha (36-year cycle)".to_string());
    if let Some(arr) = g(d, "yogini").as_array() {
        for y in arr {
            let extra = if g(y, "is_balance").as_bool().unwrap_or(false) {
                format!(", {} remaining", ev(g(y, "years")))
            } else {
                String::new()
            };
            let tot = if !g(y, "total_years").is_null() {
                g(y, "total_years")
            } else {
                g(y, "years")
            };
            l.push(format!(
                "* {} ({}, {} yrs{}): {} to {}",
                ev(g(y, "name")),
                ev(g(y, "lord")),
                ev(tot),
                extra,
                ev(g(y, "start")),
                ev(g(y, "end"))
            ));
            if let Some(subs) = g(y, "sub_periods").as_array() {
                for s in subs {
                    l.push(format!(
                        "  - {}-{} ({}): {} to {}",
                        ev(g(y, "name")),
                        ev(g(s, "name")),
                        ev(g(s, "lord")),
                        ev(g(s, "start")),
                        ev(g(s, "end"))
                    ));
                }
            }
        }
    }

    l.push(String::new());
    l.push("#### Char Dasha (Jaimini)".to_string());
    if let Some(arr) = g(d, "char_dasha").as_array() {
        for c in arr {
            l.push(format!(
                "* {} ({} yrs): {} to {}",
                ev(g(c, "sign")),
                ev(g(c, "years")),
                ev(g(c, "start")),
                ev(g(c, "end"))
            ));
        }
    }

    l.push(String::new());
    l.push("#### Lal Kitab Dasha (35-year cycle)".to_string());
    if let Some(arr) = g(d, "lal_kitab_dasha").as_array() {
        for lk in arr {
            l.push(format!(
                "* {} ({} yrs, Cycle {}): {} to {}",
                ev(g(lk, "planet")),
                ev(g(lk, "years")),
                ev(g(lk, "cycle")),
                ev(g(lk, "start")),
                ev(g(lk, "end"))
            ));
        }
    }

    let j = g(d, "jaimini");
    l.push(String::new());
    l.push("#### Jaimini".to_string());
    if let Some(arr) = g(j, "chara_karakas").as_array() {
        for k in arr {
            let dms = match g(k, "dms") {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => py_repr(other),
            };
            l.push(
                format!(
                    "* {} ({}): {} {}",
                    ev(g(k, "title")),
                    ev(g(k, "significance")),
                    ev(g(k, "planet")),
                    dms
                )
                .trim()
                .to_string(),
            );
        }
    }
    l.push(format!(
        "* Atmakaraka: {} | Karakamsa: {}",
        ev(g(j, "atmakaraka")),
        ev(g(j, "karakamsa_sign_name"))
    ));
    if let Value::Object(avas) = g(j, "avasthas") {
        for (pl, a) in avas {
            l.push(format!(
                "* Avastha {}: Baladi {} | Jagratadi {} | Deeptadi {}",
                pl,
                ev(g(a, "baladi")),
                ev(g(a, "jagratadi")),
                ev(g(a, "deeptadi"))
            ));
        }
    }

    let fr_planets = [
        "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
    ];

    let temporal = g(d, "temporal_friendship");
    if truthy(temporal) {
        l.push(String::new());
        l.push("#### Temporal Friendship (M = friend, S = enemy, - = neutral)".to_string());
        for p1 in fr_planets {
            let mut cells = Vec::new();
            for p2 in fr_planets {
                if p1 == p2 {
                    cells.push("x".to_string());
                } else {
                    let val = str_or(g(g(temporal, p1), p2), "");
                    if val.starts_with("Mitra") {
                        cells.push("M".to_string());
                    } else if val.starts_with("Shatru") {
                        cells.push("S".to_string());
                    } else {
                        cells.push("-".to_string());
                    }
                }
            }
            l.push(format!("* {}: {}", p1, cells.join(" ")));
        }
    }

    let panchadha = g(d, "panchadha_friendship");
    if truthy(panchadha) {
        l.push(String::new());
        l.push("#### Panchadha Maitri".to_string());
        for p1 in fr_planets {
            let mut cells = Vec::new();
            for p2 in fr_planets {
                if p1 == p2 {
                    cells.push("x".to_string());
                } else {
                    cells.push(short(&str_or(g(g(panchadha, p1), p2), "")));
                }
            }
            l.push(format!("* {}: {}", p1, cells.join(" ")));
        }
    }

    let rp = g(d, "kp_ruling_planets");
    l.push(String::new());
    l.push("#### KP System".to_string());
    l.push(format!(
        "* Ruling Planets - Lagna: Sign {} | Nak {} | Sub {} || Moon: Sign {} | Nak {} | Sub {} || Day Lord: {}",
        ev(g(rp, "lagna_rasi_lord")),
        ev(g(rp, "lagna_nak_lord")),
        ev(g(rp, "lagna_sub_lord")),
        ev(g(rp, "moon_rasi_lord")),
        ev(g(rp, "moon_nak_lord")),
        ev(g(rp, "moon_sub_lord")),
        ev(g(rp, "day_lord"))
    ));
    if let Some(arr) = g(d, "kp_cusps").as_array() {
        for c in arr {
            l.push(format!(
                "* Cusp {}: {} {} | Nak {} ({}) | Sub {} | Sub-Sub {}",
                ev(g(c, "cusp")),
                ev(g(c, "sign")),
                ev(g(c, "dms")),
                ev(g(c, "nakshatra")),
                ev(g(c, "nak_lord")),
                ev(g(c, "sub_lord")),
                ev(g(c, "sub_sub_lord"))
            ));
        }
    }
    if let Some(arr) = g(d, "kp_significators").as_array() {
        for s in arr {
            l.push(format!(
                "* House {} (Lord {}, Occupants {}): L1 {} | L2 {} | L3 {} | L4 {}",
                ev(g(s, "house")),
                ev(g(s, "lord")),
                ev(g(s, "occupants")),
                ev(g(s, "level1")),
                ev(g(s, "level2")),
                ev(g(s, "level3")),
                ev(g(s, "level4"))
            ));
        }
    }

    l.push(String::new());
    l.push("#### Lal Kitab Table".to_string());
    if let Some(arr) = g(d, "lal_kitab_table").as_array() {
        for r in arr {
            l.push(format!(
                "* {}: House {} {} | Soya {} | Kismat {} | Jaganewala {} | {}",
                ev(g(r, "planet")),
                ev(g(r, "house")),
                ev(g(r, "sign")),
                ev(g(r, "soya")),
                ev(g(r, "kismat")),
                ev(g(r, "jaganewala")),
                ev(g(r, "nature"))
            ));
        }
    }

    let ss = g(d, "sade_sati");
    l.push(String::new());
    l.push("#### Sade Sati".to_string());
    if let Some(arr) = g(ss, "sade_sati_phases").as_array() {
        for s in arr {
            l.push(format!(
                "* {} {} (Saturn in {}): {} to {} [{}]",
                ev(g(s, "cycle")),
                ev(g(s, "phase")),
                ev(g(s, "shani_rashi")),
                ev(g(s, "start")),
                ev(g(s, "end")),
                ev(g(s, "status"))
            ));
        }
    }
    l.push("#### Chhota Panoti (Dhaiya)".to_string());
    if let Some(arr) = g(ss, "dhaiya_info").as_array() {
        for s in arr {
            if g(s, "start").is_null() || g(s, "end").is_null() {
                continue;
            }
            if matches!(g(s, "start"), Value::String(x) if x.is_empty()) {
                continue;
            }
            if matches!(g(s, "end"), Value::String(x) if x.is_empty()) {
                continue;
            }
            l.push(format!(
                "* {} (Saturn in {}): {} to {} [{}]",
                ev(g(s, "name")),
                ev(g(s, "sign")),
                ev(g(s, "start")),
                ev(g(s, "end")),
                ev(g(s, "status"))
            ));
        }
    }

    let vp = g(d, "varshphal");
    let vp_sign_name = |longitude: &Value| -> String {
        match longitude.as_f64() {
            Some(x) if x.is_finite() => ZODIAC[sign_of(x)].to_string(),
            _ => "-".to_string(),
        }
    };

    l.push(String::new());
    l.push(format!(
        "#### Varshphal (Solar Return {})",
        ev(g(vp, "year"))
    ));
    l.push(format!(
        "* Varshphal Lagna: {} (Lord {}) | Muntha: {} (Lord {}, House {} from Varsha Lagna)",
        ev(g(vp, "varshphal_lagna_sign")),
        ev(g(vp, "varshphal_lagna_lord")),
        ev(g(vp, "muntha_sign")),
        ev(g(vp, "muntha_lord")),
        ev(g(vp, "muntha_house"))
    ));
    if let Value::Object(planets) = g(vp, "planets") {
        for (pn, pl) in planets {
            let sid = g(pl, "sidereal");
            let deg_in = match sid.as_f64() {
                Some(x) => format!("{:.2}", norm360(x) % 30.0),
                None => "-".to_string(),
            };
            let mut flags = String::new();
            if g(pl, "is_retrograde").as_bool().unwrap_or(false) {
                flags.push_str(" (R)");
            }
            if g(pl, "is_combust").as_bool().unwrap_or(false) {
                flags.push_str(" (C)");
            }
            l.push(format!(
                "* Varshphal {}: {} in {}{}",
                pn,
                deg_in,
                vp_sign_name(sid),
                flags
            ));
        }
    }

    l.push(String::new());
    l.push("#### Shodashvarga Matrix (sign and house from Lagna per varga)".to_string());
    if let Some(arr) = g(d, "shodashvarga_bhav_matrix").as_array() {
        for row in arr {
            let cells = VARGAS
                .iter()
                .map(|k| format!("{} {}", k, ev(g(row, k))))
                .collect::<Vec<_>>()
                .join(" | ");
            l.push(format!("* {}: {}", ev(g(row, "body")), cells));
        }
    }

    // --- Extended modules ---
    let mug = g(d, "mangal_dosha");
    l.push(String::new());
    l.push("#### Mangal Dosha".to_string());
    let mug_houses = g(mug, "houses");
    l.push(format!(
        "* Mars in {} | From Lagna {} | Moon {} | Venus {}",
        ev(g(mug, "mars_sign")),
        ev(g(mug_houses, "Lagna")),
        ev(g(mug_houses, "Moon")),
        ev(g(mug_houses, "Venus"))
    ));
    let cancels = match g(mug, "cancellations").as_array() {
        Some(a) if !a.is_empty() => a.iter().map(ev).collect::<Vec<_>>().join(", "),
        _ => "none".to_string(),
    };
    l.push(format!(
        "* Dosha: {} | Cancellations: {}",
        if g(mug, "has_dosha").as_bool().unwrap_or(false) {
            "Yes"
        } else {
            "No"
        },
        cancels
    ));

    l.push(String::new());
    l.push("#### Upagrahas".to_string());
    if let Some(arr) = g(g(d, "upagrahas"), "entries").as_array() {
        for u in arr {
            let repeat = if g(u, "is_primary").as_bool().unwrap_or(false) {
                ""
            } else {
                " (repeat part)"
            };
            l.push(format!(
                "* {}{}: {} {} | Nak {} pada {} | House {} | {}",
                ev(g(u, "name")),
                repeat,
                ev(g(u, "sign")),
                ev(g(u, "degree")),
                ev(g(u, "nakshatra")),
                ev(g(u, "pada")),
                ev(g(u, "house_from_lagna")),
                ev(g(u, "source"))
            ));
        }
    }

    let goch = g(d, "gochara");
    l.push(String::new());
    l.push(format!(
        "#### Gochara (transits on {})",
        ev(g(goch, "as_of"))
    ));
    if let Some(arr) = g(goch, "positions").as_array() {
        for gg in arr {
            l.push(format!(
                "* {}: {} {} | Nak {} pada {} | House from Lagna {} | from Moon {} | {}",
                ev(g(gg, "planet")),
                ev(g(gg, "sign")),
                ev(g(gg, "degree")),
                ev(g(gg, "nakshatra")),
                ev(g(gg, "pada")),
                ev(g(gg, "house_from_lagna")),
                ev(g(gg, "house_from_moon")),
                if truthy(g(gg, "favourable")) {
                    "Favourable"
                } else {
                    "Not favourable"
                }
            ));
        }
    }

    let muh = g(d, "muhurta");
    l.push(String::new());
    l.push(format!("#### Muhurta ({})", ev(g(muh, "date"))));
    l.push(format!(
        "* Sunrise {} | Sunset {} | Next sunrise {}",
        ev(g(muh, "sunrise")),
        ev(g(muh, "sunset")),
        ev(g(muh, "next_sunrise"))
    ));
    for key in ["rahu_kaal", "yamaganda", "gulika_kaal"] {
        let seg = g(muh, key);
        l.push(format!(
            "* {}: {} - {}",
            ev(g(seg, "name")),
            ev(g(seg, "start")),
            ev(g(seg, "end"))
        ));
    }
    l.push("* Choghadiya:".to_string());
    if let Some(arr) = g(muh, "choghadiya").as_array() {
        for c in arr {
            l.push(format!(
                "  * {} {}: {} - {} [{}]",
                ev(g(c, "period")),
                ev(g(c, "name")),
                ev(g(c, "start")),
                ev(g(c, "end")),
                ev(g(c, "quality"))
            ));
        }
    }
    l.push("* Hora:".to_string());
    if let Some(arr) = g(muh, "hora").as_array() {
        for h in arr {
            l.push(format!(
                "  * {}. {} ({}): {} - {}",
                ev(g(h, "number")),
                ev(g(h, "lord")),
                ev(g(h, "period")),
                ev(g(h, "start")),
                ev(g(h, "end"))
            ));
        }
    }

    let sc = g(d, "sudarshana_chakra");
    l.push(String::new());
    l.push(format!(
        "#### Sudarshana Chakra (age {}, active house {})",
        ev(g(sc, "age")),
        ev(g(sc, "active_house"))
    ));
    if let Value::Object(wheels) = g(sc, "wheels") {
        for (wheel, houses) in wheels {
            let active = match houses {
                Value::Array(a) => a
                    .iter()
                    .find(|h| g(h, "active_for_age").as_bool().unwrap_or(false))
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new())),
                _ => Value::Object(Map::new()),
            };
            let planets = match g(&active, "planets").as_array() {
                Some(a) if !a.is_empty() => a.iter().map(ev).collect::<Vec<_>>().join(", "),
                _ => "none".to_string(),
            };
            l.push(format!(
                "* From {}: active {} - {} (lord {}) | planets {}",
                wheel,
                ev(g(&active, "house")),
                ev(g(&active, "sign")),
                ev(g(&active, "lord")),
                planets
            ));
        }
    }

    let ap = g(d, "arudha_padas");
    l.push(String::new());
    l.push("#### Arudha Padas".to_string());
    if let Value::Object(padas) = g(ap, "padas") {
        for (k, v) in padas {
            let exception = if g(v, "exception_applied").as_bool().unwrap_or(false) {
                " [exception applied]"
            } else {
                ""
            };
            l.push(format!(
                "* {}: {} (from {}, lord {} in {}){}",
                k,
                ev(g(v, "arudha_sign")),
                ev(g(v, "house_sign")),
                ev(g(v, "lord")),
                ev(g(v, "lord_sign")),
                exception
            ));
        }
    }

    l.push(String::new());
    l.push("#### Argala / Virodhargala".to_string());
    if let Some(arr) = g(g(d, "argala"), "rows").as_array() {
        for row in arr {
            l.push(format!(
                "* House {}: Argala {} | Virodha {} | Net {}",
                ev(g(row, "house")),
                ev(g(row, "argala_count")),
                ev(g(row, "virodha_count")),
                ev(g(row, "net"))
            ));
        }
    }

    let hs = g(d, "house_systems");
    l.push(String::new());
    l.push("#### House Systems".to_string());
    if let Some(arr) = g(hs, "planets").as_array() {
        for pl in arr {
            l.push(format!(
                "* {}: Whole {} | Equal {} | Sripati {} | KP Placidus {}",
                ev(g(pl, "name")),
                ev(g(pl, "whole_sign")),
                ev(g(pl, "equal_house")),
                ev(g(pl, "sripati_chalit")),
                ev(g(pl, "kp_placidus"))
            ));
        }
    }
    if let Some(arr) = g(hs, "bhava_madhya_sandhi").as_array() {
        for bh in arr {
            l.push(format!(
                "* Bhava {}: Sandhi {} | Madhya {} | End {}",
                ev(g(bh, "house")),
                ev(g(bh, "begin_dms")),
                ev(g(bh, "madhya_dms")),
                ev(g(bh, "end_dms"))
            ));
        }
    }

    let vd = g(d, "vimshottari_deep");
    if truthy(vd) {
        let ch = g(vd, "chain");
        l.push(String::new());
        l.push(format!(
            "#### Vimshottari deep levels ({})",
            ev(g(vd, "as_of"))
        ));
        l.push(format!(
            "* MD {} > AD {} > PD {} > SD {} > PrD {}",
            ev(g(ch, "mahadasha")),
            ev(g(ch, "antardasha")),
            ev(g(ch, "pratyantardasha")),
            ev(g(ch, "sookshma")),
            ev(g(ch, "prana"))
        ));
        if let Some(arr) = g(vd, "prana").as_array() {
            for r in arr {
                l.push(format!(
                    "  * Prana {}: {} to {}",
                    ev(g(r, "lord")),
                    ev(g(r, "start")),
                    ev(g(r, "end"))
                ));
            }
        }
    }

    let ast_ = g(d, "ashtottari");
    l.push(String::new());
    l.push("#### Ashtottari Dasha".to_string());
    l.push(format!(
        "* Balance: {} | Group lord {} | Moon nakshatra {}",
        ev(g(ast_, "balance")),
        ev(g(ast_, "group_lord")),
        ev(g(ast_, "moon_nakshatra_number"))
    ));
    let app_ = g(ast_, "applicability");
    if truthy(app_) {
        l.push(format!(
            "* Applicability: {} - Rahu is {} from the Lagna lord",
            if g(app_, "applies").as_bool().unwrap_or(false) {
                "Yes"
            } else {
                "No"
            },
            ev(g(app_, "rahu_house_from_lagna_lord"))
        ));
    }
    if let Some(arr) = g(ast_, "mahadashas").as_array() {
        for m in arr {
            l.push(format!(
                "* {}: {} to {} ({}y){}",
                ev(g(m, "lord")),
                ev(g(m, "start")),
                ev(g(m, "end")),
                ev(g(m, "years")),
                if g(m, "is_balance").as_bool().unwrap_or(false) {
                    " [balance]"
                } else {
                    ""
                }
            ));
            if let Some(ads) = g(m, "antardashas").as_array() {
                for a in ads {
                    l.push(format!(
                        "  * {}: {} to {}",
                        ev(g(a, "lord")),
                        ev(g(a, "start")),
                        ev(g(a, "end"))
                    ));
                }
            }
        }
    }

    l.push(String::new());
    l.push("---".to_string());
    l.push("*Generated by Jyotishya Siddhanta single-page suite. Paste this whole message to your AI for interpretation.*".to_string());
    l.join("\n")
}
