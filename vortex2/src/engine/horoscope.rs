//! Full horoscope assembly - reproduces the `calculate_full_horoscope` JSON schema.

use chrono::{Duration, NaiveDateTime};
use serde_json::{json, Map, Value};

use super::constants::*;
use super::core::*;
use super::dasha::*;
use super::extras::*;
use super::kp::*;
use super::strength::*;

pub struct ChartRequest {
    pub birth_local: NaiveDateTime,
    pub lat: f64,
    pub lon: f64,
    pub target_year: i32,
    pub tz_offset: f64,
}

pub fn compute_chart(
    birth_local: NaiveDateTime,
    lat: f64,
    lon: f64,
    target_year: i32,
    tz_offset: f64,
) -> Result<Value, String> {
    calculate_full_horoscope(&ChartRequest {
        birth_local,
        lat,
        lon,
        target_year,
        tz_offset,
    })
}

pub fn calculate_full_horoscope(req: &ChartRequest) -> Result<Value, String> {
    let birth_dt = req.birth_local;
    let tz_offset = req.tz_offset;
    let lat = req.lat;
    let lon = req.lon;
    let target_year = req.target_year;

    let utc_dt = birth_dt - Duration::seconds((tz_offset * 3600.0).round() as i64);
    let jd = jd_from_naive(utc_dt);

    let ayan_lahiri = ayan_lahiri(jd);
    let ayan_kp = ayan_kp(jd);

    let asc = calculate_ascendant(jd, lat, lon);
    let lagna_sid = asc.sidereal;
    let mc_sid = asc.mc_sidereal;
    let lagna_sign_idx = (lagna_sid / 30.0).floor() as usize % 12;

    let planets = calculate_planetary_positions(jd, lat, lon);
    let sun_sid = planets["Sun"].sidereal;
    let moon_sid = planets["Moon"].sidereal;

    let panchanga =
        calculate_panchanga(jd, lat, lon, sun_sid, moon_sid, utc_dt, tz_offset);

    let chalit_cusps = calculate_sripati_chalit(lagna_sid, mc_sid);
    let kp_cusps = calculate_placidus_kp_cusps(jd, lat, lon, jd);

    let moon_nak = nakshatra_info(moon_sid);
    let moon_sign_idx = (moon_sid / 30.0).floor() as usize % 12;
    let nak_idx = moon_nak["nak_idx"].as_u64().unwrap_or(0) as usize;
    let avk_nak = AVKAHADA_NAK_DATA[nak_idx % 27];
    let ghatak = ghatak_row(moon_sign_idx);

    let moon_house = (moon_sign_idx + 12 - lagna_sign_idx) % 12 + 1;
    let paya = if [1, 6, 11].contains(&moon_house) {
        "Swarna (Gold)"
    } else if [2, 5, 9].contains(&moon_house) {
        "Rajata (Silver)"
    } else if [3, 7, 10].contains(&moon_house) {
        "Tamra (Copper)"
    } else {
        "Loha (Iron)"
    };

    let avkahada = json!({
        "varna": SIGN_VARNA[moon_sign_idx],
        "vashya": SIGN_VASHYA[moon_sign_idx],
        "yoni": avk_nak.0,
        "gana": avk_nak.1,
        "nadi": avk_nak.2,
        "tatva": SIGN_TATVA[moon_sign_idx],
        "paya": paya,
        "varna_lord": SIGN_LORDS[moon_sign_idx],
    });

    let sun_sign_indian = SIGNS[(sun_sid / 30.0).floor() as usize % 12];
    let sun_sign_western = SIGNS[(planets["Sun"].tropical / 30.0).floor() as usize % 12];
    let lagna_lord = SIGN_LORDS[lagna_sign_idx];
    let rasi_lord = SIGN_LORDS[moon_sign_idx];

    // Shodashvargas
    let mut shodashvargas = Map::new();
    for &p in ALL_NINE.iter() {
        shodashvargas.insert(p.to_string(), vargas_json(planets[p].sidereal));
    }
    shodashvargas.insert("Lagna".into(), vargas_json(lagna_sid));

    let (_tat, panchadha) = temporal_and_panchadha(&planets);
    let jaimini = calculate_jaimini_karakas(&planets, &panchadha);

    let isht_h = panchanga["isht_hours"].as_f64().unwrap_or(6.0);
    let day_dur_h = panchanga["day_duration_hours"].as_f64().unwrap_or(12.0);
    let day_idx = panchanga["vara"]["day_idx"].as_u64().unwrap_or(0) as usize;

    let sb = calculate_shadbala_and_bhavabala(
        &planets,
        lagna_sid,
        &chalit_cusps,
        isht_h,
        day_dur_h,
        day_idx,
        sun_sid,
        Some(birth_dt.format("%Y").to_string().parse::<i32>().unwrap_or(2000)),
        tz_offset,
    );

    let ashtakvarga = calculate_ashtakvarga(&planets, lagna_sid);
    let aspects = calculate_aspects(&planets, &chalit_cusps, &kp_cusps);

    let vimshottari = calculate_vimshottari_dasha(moon_sid, birth_dt);
    let yogini = calculate_yogini_dasha(moon_sid, birth_dt);
    let char_dasha = calculate_char_dasha(lagna_sid, birth_dt, &planets);
    let lal_kitab_dasha = calculate_lal_kitab_dasha(birth_dt);

    let day_lord = panchanga["vara"]["lord"].as_str().unwrap_or("Sun");
    let kp_ruling = kp_ruling_planets(
        asc.tropical,
        planets["Moon"].tropical,
        ayan_kp,
        &kp_cusps,
        day_lord,
    );
    let kp_sig = kp_significators(&planets, ayan_kp, &kp_cusps);

    let permanent_friendship = permanent_friendship();
    let temporal_friendship = temporal_and_panchadha(&planets).0;

    let lal_kitab_table = calculate_lal_kitab_table(&planets);
    let today = today_local();
    let sade_sati = calculate_sade_sati(moon_sid, birth_dt, today);

    let varshphal = calculate_varshphal(
        sun_sid,
        lagna_sign_idx,
        birth_dt.format("%Y").to_string().parse::<i32>().unwrap_or(2000),
        target_year,
        lat,
        lon,
        Some(birth_dt),
        tz_offset,
    );

    let shodashvarga_bhav_matrix = calculate_shodashvarga_bhav_matrix(&planets, lagna_sid);
    let upagrahas =
        calculate_upagrahas(birth_dt, &panchanga, lat, lon, tz_offset, sun_sid, lagna_sign_idx);
    let gochara = calculate_gochara(
        &planets,
        lagna_sign_idx,
        moon_sign_idx,
        lat,
        lon,
        tz_offset,
        today,
    );
    let muhurta = calculate_muhurta(lat, lon, tz_offset, today);
    let sudarshana_chakra =
        calculate_sudarshana_chakra(&planets, lagna_sid, sun_sid, moon_sid, birth_dt, today);
    let arudha_padas = calculate_arudha_padas(&planets, lagna_sid);
    let argala = calculate_argala(&planets, lagna_sid);
    let house_systems = calculate_house_systems(
        &planets,
        lagna_sid,
        &chalit_cusps,
        &kp_cusps,
        ayan_lahiri,
        ayan_kp,
    );
    let mangal_dosha = calculate_mangal_dosha(&planets, lagna_sid);
    let vimshottari_deep = calculate_vimshottari_deep(&vimshottari, today);
    let ashtottari = calculate_ashtottari_dasha(moon_sid, birth_dt, Some(lagna_sid), Some(&planets));

    // Planets summary with Sripati Chalit house limits.
    let mut planets_summary = Vec::with_capacity(9);
    for &name in ALL_NINE.iter() {
        let p = &planets[name];
        let s_info = sign_info(p.sidereal);
        let n_info = nakshatra_info(p.sidereal);

        let plon = p.sidereal.rem_euclid(360.0);
        let mut chalit_house = 1usize;
        for ch in &chalit_cusps {
            let beg = ch["begin"].as_f64().unwrap_or(0.0).rem_euclid(360.0);
            let end = ch["end"].as_f64().unwrap_or(0.0).rem_euclid(360.0);
            let inside = if beg < end {
                beg <= plon && plon < end
            } else {
                plon >= beg || plon < end
            };
            if inside {
                chalit_house = ch["house"].as_u64().unwrap_or(1) as usize;
                break;
            }
        }

        planets_summary.push(json!({
            "name": name,
            "sign": s_info["sign_name"],
            "sign_lord": s_info["sign_lord"],
            "degree_str": s_info["dms"],
            "degree_val": round4(p.sidereal),
            "house": chalit_house,
            "latitude": round4(p.latitude),
            "speed": round4(p.speed),
            "is_retrograde": p.is_retrograde,
            "is_combust": p.is_combust,
            "nakshatra": n_info["name"],
            "nak_lord": n_info["lord"],
            "pada": n_info["pada"],
        }));
    }

    let lagna_sign_info = sign_info(lagna_sid);
    let lagna_nak_info = nakshatra_info(lagna_sid);

    let birth_details = json!({
        "date_str": birth_dt.format("%d-%m-%Y %H:%M:%S").to_string(),
        "latitude": lat,
        "longitude": lon,
        "julian_day": (jd * 100000.0).round() / 100000.0,
        "sidereal_time": round4(asc.ramc),
        "obliquity": round4(true_obliquity(jd)),
        "ayanamsa_lahiri": round4(ayan_lahiri_mean(jd)),
        "ayanamsa_lahiri_true": round4(ayan_lahiri),
        "ayanamsa_kp": round4(ayan_kp),
        "sun_sign_indian": sun_sign_indian,
        "sun_sign_western": sun_sign_western,
        "lagna_degree": round4(lagna_sid),
        "lagna_sign": lagna_sign_info["sign_name"],
        "lagna_sign_idx": lagna_sign_idx,
        "lagna_dms": lagna_sign_info["dms"],
        "lagna_lord": lagna_lord,
        "lagna_nakshatra": format!(
            "{} (Pada {})",
            lagna_nak_info["name"].as_str().unwrap_or(""),
            lagna_nak_info["pada"].as_u64().unwrap_or(1)
        ),
        "lagna_nak_lord": lagna_nak_info["lord"],
        "rasi_name": SIGNS[moon_sign_idx],
        "rasi_lord": rasi_lord,
        "moon_nakshatra": format!(
            "{} (Pada {})",
            moon_nak["name"].as_str().unwrap_or(""),
            moon_nak["pada"].as_u64().unwrap_or(1)
        ),
        "moon_nak_lord": moon_nak["lord"],
    });

    Ok(json!({
        "birth_details": birth_details,
        "panchanga": panchanga,
        "avkahada": avkahada,
        "ghatak": ghatak,
        "planets_summary": planets_summary,
        "chalit_cusps": chalit_cusps,
        "kp_cusps": kp_cusps,
        "kp_ruling_planets": kp_ruling,
        "kp_significators": kp_sig,
        "shodashvargas": Value::Object(shodashvargas),
        "jaimini": jaimini,
        "shadbala": sb.shadbala,
        "bhavabala": sb.bhavabala,
        "varshapati": sb.varshapati,
        "ashtakvarga": ashtakvarga,
        "aspects": aspects,
        "vimshottari": vimshottari,
        "yogini": yogini,
        "char_dasha": char_dasha,
        "lal_kitab_dasha": lal_kitab_dasha,
        "permanent_friendship": permanent_friendship,
        "temporal_friendship": temporal_friendship,
        "panchadha_friendship": panchadha,
        "lal_kitab_table": lal_kitab_table,
        "sade_sati": sade_sati,
        "varshphal": varshphal,
        "shodashvarga_bhav_matrix": shodashvarga_bhav_matrix,
        "upagrahas": upagrahas,
        "gochara": gochara,
        "muhurta": muhurta,
        "sudarshana_chakra": sudarshana_chakra,
        "arudha_padas": arudha_padas,
        "argala": argala,
        "house_systems": house_systems,
        "mangal_dosha": mangal_dosha,
        "vimshottari_deep": vimshottari_deep,
        "ashtottari": ashtottari,
    }))
}
