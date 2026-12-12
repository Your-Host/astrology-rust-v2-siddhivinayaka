//! Classical yoga / dosha detection and Jaimini Ishta-Devata.
//! Faithful port of `yogas.py` (names, categories and raw evidence only).

use std::collections::{HashMap, HashSet};

use serde_json::{json, Map, Value};

use crate::engine::constants::ALL_NINE;

const SIGNS: [&str; 12] = [
    "Aries (Mesha)",
    "Taurus (Vrishabha)",
    "Gemini (Mithuna)",
    "Cancer (Karka)",
    "Leo (Simha)",
    "Virgo (Kanya)",
    "Libra (Tula)",
    "Scorpio (Vrishchika)",
    "Sagittarius (Dhanu)",
    "Capricorn (Makara)",
    "Aquarius (Kumbha)",
    "Pisces (Meena)",
];

const SIGN_LORDS: [&str; 12] = [
    "Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter",
    "Saturn", "Saturn", "Jupiter",
];

fn own_signs(name: &str) -> &'static [usize] {
    match name {
        "Sun" => &[4],
        "Moon" => &[3],
        "Mars" => &[0, 7],
        "Mercury" => &[2, 5],
        "Jupiter" => &[8, 11],
        "Venus" => &[1, 6],
        "Saturn" => &[9, 10],
        _ => &[],
    }
}

fn exaltation(name: &str) -> Option<usize> {
    match name {
        "Sun" => Some(0),
        "Moon" => Some(1),
        "Mars" => Some(9),
        "Mercury" => Some(5),
        "Jupiter" => Some(3),
        "Venus" => Some(11),
        "Saturn" => Some(6),
        "Rahu" => Some(1),
        "Ketu" => Some(7),
        _ => None,
    }
}

fn debilitation(name: &str) -> Option<usize> {
    match name {
        "Sun" => Some(6),
        "Moon" => Some(7),
        "Mars" => Some(3),
        "Mercury" => Some(11),
        "Jupiter" => Some(9),
        "Venus" => Some(5),
        "Saturn" => Some(0),
        "Rahu" => Some(7),
        "Ketu" => Some(1),
        _ => None,
    }
}

fn is_kendra(h: usize) -> bool {
    matches!(h, 1 | 4 | 7 | 10)
}
fn is_trikona(h: usize) -> bool {
    matches!(h, 1 | 5 | 9)
}
fn is_dusthana(h: usize) -> bool {
    matches!(h, 6 | 8 | 12)
}
fn is_upachaya(h: usize) -> bool {
    matches!(h, 3 | 6 | 10 | 11)
}
fn is_benefic(name: &str) -> bool {
    matches!(name, "Jupiter" | "Venus" | "Mercury" | "Moon")
}
fn is_malefic(name: &str) -> bool {
    matches!(name, "Sun" | "Mars" | "Saturn" | "Rahu" | "Ketu")
}

fn special_aspects(name: &str) -> &'static [usize] {
    match name {
        "Mars" => &[4, 7, 8],
        "Jupiter" => &[5, 7, 9],
        "Saturn" => &[3, 7, 10],
        "Rahu" | "Ketu" => &[5, 7, 9],
        _ => &[7],
    }
}

fn deity_by_planet(name: &str) -> &'static str {
    match name {
        "Sun" => "Shiva / Surya Narayana",
        "Moon" => "Parvati / Gauri",
        "Mars" => "Subrahmanya / Hanuman",
        "Mercury" => "Vishnu (Narayana)",
        "Jupiter" => "Dattatreya / Vishnu",
        "Venus" => "Lakshmi / Gauri",
        "Saturn" => "Kali / Hanuman",
        "Rahu" => "Durga / Narasimha",
        "Ketu" => "Ganesha",
        _ => "\u{2014}",
    }
}

fn deity_by_sign(sign: usize) -> &'static str {
    match sign {
        0 => "Hanuman / Subrahmanya",
        1 => "Lakshmi",
        2 => "Vishnu (Narayana)",
        3 => "Parvati / Gauri",
        4 => "Shiva / Surya",
        5 => "Vishnu (Narayana)",
        6 => "Lakshmi",
        7 => "Kali / Durga",
        8 => "Dattatreya",
        9 => "Hanuman / Kali",
        10 => "Varaha / Vishnu",
        _ => "Matsya / Vishnu",
    }
}

fn is_movable(s: usize) -> bool {
    matches!(s, 0 | 3 | 6 | 9)
}
fn is_fixed(s: usize) -> bool {
    matches!(s, 1 | 4 | 7 | 10)
}
fn is_dual(s: usize) -> bool {
    matches!(s, 2 | 5 | 8 | 11)
}

fn sign_idx_of(p: &Value) -> usize {
    let deg = p
        .get("degree_val")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    ((deg / 30.0).floor() as i64).rem_euclid(12) as usize
}
fn house_of(p: &Value) -> usize {
    p.get("house").and_then(|v| v.as_u64()).unwrap_or(1) as usize
}

struct Chart {
    planets: HashMap<String, Value>,
    order: Vec<String>,
    lagna_sign: usize,
    moon_sign: usize,
    moon_degree: f64,
    moon_nak_idx: usize,
    sun_sign: usize,
    jupiter_sign: usize,
    d9: HashMap<String, usize>,
    d9_lagna: usize,
}

impl Chart {
    fn new(data: &Value) -> Self {
        let mut planets = HashMap::new();
        let mut order = Vec::new();
        if let Some(arr) = data.get("planets_summary").and_then(|v| v.as_array()) {
            for p in arr {
                if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                    planets.insert(name.to_string(), p.clone());
                    order.push(name.to_string());
                }
            }
        }
        let lagna_sign = data
            .get("birth_details")
            .and_then(|v| v.get("lagna_sign_idx"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .rem_euclid(12) as usize;
        let moon_degree = planets
            .get("Moon")
            .and_then(|p| p.get("degree_val"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let moon_sign = planets.get("Moon").map(sign_idx_of).unwrap_or(0);
        let moon_nak_idx = ((moon_degree / (360.0 / 27.0)).floor() as i64).rem_euclid(27) as usize;
        let sun_sign = planets.get("Sun").map(sign_idx_of).unwrap_or(0);
        let jupiter_sign = planets.get("Jupiter").map(sign_idx_of).unwrap_or(0);
        let mut d9 = HashMap::new();
        for &name in ALL_NINE.iter() {
            let v = data
                .get("shodashvargas")
                .and_then(|s| s.get(name))
                .and_then(|s| s.get("D9"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                .rem_euclid(12) as usize;
            d9.insert(name.to_string(), v);
        }
        let d9_lagna = data
            .get("shodashvargas")
            .and_then(|s| s.get("Lagna"))
            .and_then(|s| s.get("D9"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .rem_euclid(12) as usize;
        Self {
            planets,
            order,
            lagna_sign,
            moon_sign,
            moon_degree,
            moon_nak_idx,
            sun_sign,
            jupiter_sign,
            d9,
            d9_lagna,
        }
    }

    fn sign(&self, name: &str) -> usize {
        self.planets.get(name).map(sign_idx_of).unwrap_or(0)
    }
    fn house(&self, name: &str) -> usize {
        self.planets.get(name).map(house_of).unwrap_or(1)
    }
    fn house_from(sign: usize, reference: usize) -> usize {
        ((sign + 12 - reference) % 12) + 1
    }
    fn house_from_lagna(&self, sign: usize) -> usize {
        Self::house_from(sign, self.lagna_sign)
    }
    fn house_from_moon(&self, sign: usize) -> usize {
        Self::house_from(sign, self.moon_sign)
    }
    fn house_from_sun(&self, sign: usize) -> usize {
        Self::house_from(sign, self.sun_sign)
    }
    fn lord_of_house(&self, house_no: usize) -> &'static str {
        let idx = (self.lagna_sign + house_no - 1) % 12;
        SIGN_LORDS[idx]
    }
    fn planets_in_house(&self, house_no: usize) -> Vec<String> {
        self.order
            .iter()
            .filter(|n| self.house(n) == house_no)
            .cloned()
            .collect()
    }
    fn planets_in_sign(&self, sign: usize) -> Vec<String> {
        self.order
            .iter()
            .filter(|n| self.sign(n) == sign)
            .cloned()
            .collect()
    }
    fn conjunct(&self, a: &str, b: &str) -> bool {
        self.sign(a) == self.sign(b)
    }
    fn aspects(&self, a: &str, b: &str) -> bool {
        let distance = ((self.sign(b) + 12 - self.sign(a)) % 12) + 1;
        special_aspects(a).contains(&distance)
    }
    fn mutual_aspect(&self, a: &str, b: &str) -> bool {
        self.aspects(a, b) && self.aspects(b, a)
    }
    fn dignity(&self, name: &str) -> &'static str {
        if matches!(name, "Rahu" | "Ketu") {
            return "Not applicable";
        }
        let s = self.sign(name);
        if Some(s) == exaltation(name) {
            return "Exalted";
        }
        if Some(s) == debilitation(name) {
            return "Debilitated";
        }
        if own_signs(name).contains(&s) {
            return "Own sign";
        }
        let lord = SIGN_LORDS[s];
        if lord == name {
            return "Own sign";
        }
        let friends: &[&str] = match name {
            "Sun" => &["Moon", "Mars", "Jupiter"],
            "Moon" => &["Sun", "Mercury"],
            "Mars" => &["Sun", "Moon", "Jupiter"],
            "Mercury" => &["Sun", "Venus"],
            "Jupiter" => &["Sun", "Moon", "Mars"],
            "Venus" => &["Mercury", "Saturn"],
            "Saturn" => &["Mercury", "Venus"],
            _ => &[],
        };
        let enemies: &[&str] = match name {
            "Sun" => &["Venus", "Saturn"],
            "Mars" => &["Mercury"],
            "Mercury" => &["Moon"],
            "Jupiter" => &["Mercury", "Venus"],
            "Venus" => &["Sun", "Moon"],
            "Saturn" => &["Sun", "Moon", "Mars"],
            _ => &[],
        };
        if friends.contains(&lord) {
            return "Friendly sign";
        }
        if enemies.contains(&lord) {
            return "Enemy sign";
        }
        "Neutral sign"
    }
    fn own_or_exalted(&self, name: &str) -> bool {
        matches!(self.dignity(name), "Own sign" | "Exalted")
    }
    fn debilitated(&self, name: &str) -> bool {
        self.dignity(name) == "Debilitated"
    }
    fn exchange(&self, a_house: usize, b_house: usize) -> bool {
        let a_lord = self.lord_of_house(a_house);
        let b_lord = self.lord_of_house(b_house);
        self.house(a_lord) == b_house && self.house(b_lord) == a_house
    }
}

fn yoga(name: &str, category: &str, evidence: Value) -> Value {
    json!({"name": name, "category": category, "evidence": evidence})
}

fn sorted_signs(signs: &HashSet<usize>) -> Vec<&'static str> {
    let mut v: Vec<usize> = signs.iter().copied().collect();
    v.sort_unstable();
    v.into_iter().map(|s| SIGNS[s]).collect()
}

fn sorted_houses(houses: &HashSet<usize>) -> Vec<usize> {
    let mut v: Vec<usize> = houses.iter().copied().collect();
    v.sort_unstable();
    v
}

fn nabhasa(c: &Chart) -> Vec<Value> {
    let mut out = Vec::new();
    let seven: [&str; 7] = [
        "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
    ];
    let signs: HashSet<usize> = seven.iter().map(|p| c.sign(p)).collect();
    let houses: HashSet<usize> = seven.iter().map(|p| c.house(p)).collect();
    let benefics: Vec<&str> = seven
        .iter()
        .copied()
        .filter(|p| matches!(*p, "Jupiter" | "Venus" | "Mercury"))
        .collect();
    let malefics: Vec<&str> = seven
        .iter()
        .copied()
        .filter(|p| matches!(*p, "Sun" | "Mars" | "Saturn"))
        .collect();

    let sankhya: [(usize, &str); 7] = [
        (7, "Veena Yoga"),
        (6, "Damini Yoga"),
        (5, "Paasa Yoga"),
        (4, "Kedara Yoga"),
        (3, "Shoola Yoga"),
        (2, "Yuga Yoga"),
        (1, "Gola Yoga"),
    ];
    if let Some((_, label)) = sankhya.iter().find(|(n, _)| *n == signs.len()) {
        out.push(yoga(
            label,
            "Nabhasa (Sankhya)",
            json!({"occupied_signs": sorted_signs(&signs), "count": signs.len()}),
        ));
    }

    if signs.iter().all(|s| is_movable(*s)) {
        out.push(yoga(
            "Rajju Yoga",
            "Nabhasa (Ashraya)",
            json!({"signs": sorted_signs(&signs), "modality": "movable"}),
        ));
    }
    if signs.iter().all(|s| is_fixed(*s)) {
        out.push(yoga(
            "Musala Yoga",
            "Nabhasa (Ashraya)",
            json!({"signs": sorted_signs(&signs), "modality": "fixed"}),
        ));
    }
    if signs.iter().all(|s| is_dual(*s)) {
        out.push(yoga(
            "Nala Yoga",
            "Nabhasa (Ashraya)",
            json!({"signs": sorted_signs(&signs), "modality": "dual"}),
        ));
    }

    let ben_kendras: HashSet<usize> = benefics
        .iter()
        .map(|p| c.house(p))
        .filter(|h| is_kendra(*h))
        .collect();
    let mal_kendras: HashSet<usize> = malefics
        .iter()
        .map(|p| c.house(p))
        .filter(|h| is_kendra(*h))
        .collect();
    if ben_kendras.len() >= 3 {
        out.push(yoga(
            "Mala Yoga",
            "Nabhasa (Dala)",
            json!({"benefics": benefics, "kendras": sorted_houses(&ben_kendras)}),
        ));
    }
    if mal_kendras.len() >= 3 {
        out.push(yoga(
            "Sarpa Yoga",
            "Nabhasa (Dala)",
            json!({"malefics": malefics, "kendras": sorted_houses(&mal_kendras)}),
        ));
    }

    let subset = |allowed: &[usize]| houses.iter().all(|h| allowed.contains(h));
    if subset(&[1, 4, 7, 10]) {
        out.push(yoga(
            "Kamala Yoga",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    if subset(&[1, 7]) {
        out.push(yoga(
            "Sakata Yoga",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    if subset(&[4, 10]) {
        out.push(yoga(
            "Vihanga Yoga",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    if subset(&[1, 5, 9]) {
        out.push(yoga(
            "Shringataka Yoga",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    for group in [[2usize, 6, 10], [3, 7, 11], [4, 8, 12]] {
        if subset(&group) {
            out.push(yoga(
                "Hala Yoga",
                "Nabhasa (Akriti)",
                json!({"houses": sorted_houses(&houses)}),
            ));
        }
    }
    let akriti_groups: [(&[usize], &str); 8] = [
        (&[1, 2, 3, 4], "Yupa Yoga"),
        (&[4, 5, 6, 7], "Ishu Yoga"),
        (&[7, 8, 9, 10], "Shakti Yoga"),
        (&[10, 11, 12, 1], "Danda Yoga"),
        (&[1, 2, 3, 4, 5, 6, 7], "Nauka Yoga"),
        (&[4, 5, 6, 7, 8, 9, 10], "Koota Yoga"),
        (&[7, 8, 9, 10, 11, 12, 1], "Chatra Yoga"),
        (&[10, 11, 12, 1, 2, 3, 4], "Chapa Yoga"),
    ];
    for (group, label) in akriti_groups {
        if subset(group) {
            out.push(yoga(
                label,
                "Nabhasa (Akriti)",
                json!({"houses": sorted_houses(&houses)}),
            ));
        }
    }
    if subset(&[1, 3, 5, 7, 9, 11]) {
        out.push(yoga(
            "Chakra Yoga",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    if subset(&[2, 4, 6, 8, 10, 12]) {
        out.push(yoga(
            "Samudra Yoga",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    if subset(&[2, 5, 8, 11]) {
        out.push(yoga(
            "Vapi Yoga (2-5-8-11)",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }
    if subset(&[3, 6, 9, 12]) {
        out.push(yoga(
            "Vapi Yoga (3-6-9-12)",
            "Nabhasa (Akriti)",
            json!({"houses": sorted_houses(&houses)}),
        ));
    }

    for (a, b) in [(1usize, 4usize), (4, 7), (7, 10), (10, 1)] {
        if subset(&[a, b]) {
            let planets: Vec<&str> = seven
                .iter()
                .copied()
                .filter(|p| c.house(p) == a || c.house(p) == b)
                .collect();
            out.push(yoga(
                "Gada Yoga",
                "Nabhasa (Akriti)",
                json!({"houses": [a, b], "planets": planets}),
            ));
        }
    }

    let ben_h: HashSet<usize> = benefics.iter().map(|p| c.house(p)).collect();
    let mal_h: HashSet<usize> = malefics.iter().map(|p| c.house(p)).collect();
    let sub_h = |set: &HashSet<usize>, allowed: &[usize]| set.iter().all(|h| allowed.contains(h));
    if sub_h(&ben_h, &[1, 7]) && sub_h(&mal_h, &[4, 10]) {
        out.push(yoga(
            "Vajra Yoga",
            "Nabhasa (Akriti)",
            json!({"benefic_houses": sorted_houses(&ben_h), "malefic_houses": sorted_houses(&mal_h)}),
        ));
    }
    if sub_h(&mal_h, &[1, 7]) && sub_h(&ben_h, &[4, 10]) {
        out.push(yoga(
            "Yava Yoga",
            "Nabhasa (Akriti)",
            json!({"malefic_houses": sorted_houses(&mal_h), "benefic_houses": sorted_houses(&ben_h)}),
        ));
    }

    out
}

pub fn detect_yogas(chart: &Value) -> Value {
    let c = Chart::new(chart);
    let mut out: Vec<Value> = Vec::new();

    // Pancha Mahapurusha
    let pm = [
        ("Mars", "Ruchaka Yoga"),
        ("Mercury", "Bhadra Yoga"),
        ("Jupiter", "Hamsa Yoga"),
        ("Venus", "Malavya Yoga"),
        ("Saturn", "Sasa Yoga"),
    ];
    for (p, yname) in pm {
        if c.own_or_exalted(p) && is_kendra(c.house(p)) {
            out.push(yoga(
                yname,
                "Pancha Mahapurusha",
                json!({
                    "planet": p, "sign": SIGNS[c.sign(p)], "house": c.house(p),
                    "dignity": c.dignity(p),
                }),
            ));
        }
    }

    // Gajakesari
    if is_kendra(c.house_from_moon(c.sign("Jupiter"))) {
        out.push(yoga(
            "Gajakesari Yoga",
            "Lunar",
            json!({
                "jupiter_sign": SIGNS[c.sign("Jupiter")],
                "jupiter_house_from_moon": c.house_from_moon(c.sign("Jupiter")),
            }),
        ));
    }

    // Chandra-Mangala
    if c.conjunct("Moon", "Mars") || c.mutual_aspect("Moon", "Mars") {
        out.push(yoga(
            "Chandra-Mangala Yoga",
            "Lunar",
            json!({
                "moon_sign": SIGNS[c.sign("Moon")], "mars_sign": SIGNS[c.sign("Mars")],
                "conjunction": c.conjunct("Moon", "Mars"),
                "mutual_aspect": c.mutual_aspect("Moon", "Mars"),
            }),
        ));
    }

    let second_moon: Vec<String> = c
        .order
        .iter()
        .filter(|n| !matches!(n.as_str(), "Sun" | "Moon"))
        .filter(|n| c.house_from_moon(c.sign(n)) == 2)
        .cloned()
        .collect();
    let twelfth_moon: Vec<String> = c
        .order
        .iter()
        .filter(|n| !matches!(n.as_str(), "Sun" | "Moon"))
        .filter(|n| c.house_from_moon(c.sign(n)) == 12)
        .cloned()
        .collect();
    if !second_moon.is_empty() && !twelfth_moon.is_empty() {
        out.push(yoga(
            "Durudhara Yoga",
            "Lunar",
            json!({"second_from_moon": second_moon, "twelfth_from_moon": twelfth_moon}),
        ));
    } else if !second_moon.is_empty() {
        out.push(yoga(
            "Sunapha Yoga",
            "Lunar",
            json!({"second_from_moon": second_moon}),
        ));
    } else if !twelfth_moon.is_empty() {
        out.push(yoga(
            "Anapha Yoga",
            "Lunar",
            json!({"twelfth_from_moon": twelfth_moon}),
        ));
    }

    let moon_conjunct: Vec<String> = c
        .order
        .iter()
        .filter(|n| !matches!(n.as_str(), "Sun" | "Moon"))
        .filter(|n| c.conjunct(n, "Moon"))
        .cloned()
        .collect();
    if second_moon.is_empty() && twelfth_moon.is_empty() && moon_conjunct.is_empty() {
        let mut cancelled = Vec::new();
        if is_kendra(c.house("Moon")) {
            cancelled.push("Moon in kendra from Lagna");
        }
        if is_kendra(c.house_from_moon(c.sign("Jupiter"))) {
            cancelled.push("Jupiter in kendra from Moon");
        }
        if c.own_or_exalted("Moon") {
            cancelled.push("Moon in own/exaltation");
        }
        out.push(yoga(
            "Kemadruma Yoga",
            "Lunar",
            json!({
                "active": cancelled.is_empty(), "cancelled_by": cancelled,
                "second_from_moon": [], "twelfth_from_moon": [],
            }),
        ));
    }

    let adhi: Vec<String> = c
        .order
        .iter()
        .filter(|n| is_benefic(n))
        .filter(|n| matches!(c.house_from_moon(c.sign(n)), 6 | 7 | 8))
        .cloned()
        .collect();
    if adhi.len() >= 2 {
        let mut houses = Map::new();
        for n in &adhi {
            houses.insert(n.clone(), json!(c.house_from_moon(c.sign(n))));
        }
        out.push(yoga(
            "Adhi Yoga",
            "Lunar",
            json!({"benefics_in_6_7_8_from_moon": adhi, "houses_from_moon": houses}),
        ));
    }

    let occupied_kendras: Vec<usize> = [1usize, 4, 7, 10]
        .into_iter()
        .filter(|h| !c.planets_in_house(*h).is_empty())
        .collect();
    if occupied_kendras.len() == 4 {
        let mut pl = Map::new();
        for h in &occupied_kendras {
            pl.insert(h.to_string(), json!(c.planets_in_house(*h)));
        }
        out.push(yoga(
            "Chatussagara Yoga",
            "Solar",
            json!({"occupied_kendras": occupied_kendras, "planets": pl}),
        ));
    }

    let jup_from_moon = c.house_from_moon(c.sign("Jupiter"));
    if matches!(jup_from_moon, 6 | 8 | 12) {
        out.push(yoga(
            "Shakata Yoga",
            "Lunar",
            json!({"jupiter_house_from_moon": jup_from_moon}),
        ));
    }

    let second_sun: Vec<String> = c
        .order
        .iter()
        .filter(|n| !matches!(n.as_str(), "Sun" | "Moon"))
        .filter(|n| c.house_from_sun(c.sign(n)) == 2)
        .cloned()
        .collect();
    let twelfth_sun: Vec<String> = c
        .order
        .iter()
        .filter(|n| !matches!(n.as_str(), "Sun" | "Moon"))
        .filter(|n| c.house_from_sun(c.sign(n)) == 12)
        .cloned()
        .collect();
    if !second_sun.is_empty() && !twelfth_sun.is_empty() {
        out.push(yoga(
            "Ubhayachari Yoga",
            "Solar",
            json!({"second_from_sun": second_sun, "twelfth_from_sun": twelfth_sun}),
        ));
    } else if !second_sun.is_empty() {
        out.push(yoga("Vesi Yoga", "Solar", json!({"second_from_sun": second_sun})));
    } else if !twelfth_sun.is_empty() {
        out.push(yoga("Vasi Yoga", "Solar", json!({"twelfth_from_sun": twelfth_sun})));
    }

    if c.conjunct("Sun", "Mercury") {
        let sun_deg = c
            .planets
            .get("Sun")
            .and_then(|p| p.get("degree_val"))
            .cloned()
            .unwrap_or(Value::Null);
        let merc_deg = c
            .planets
            .get("Mercury")
            .and_then(|p| p.get("degree_val"))
            .cloned()
            .unwrap_or(Value::Null);
        let combust = c
            .planets
            .get("Mercury")
            .and_then(|p| p.get("is_combust"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        out.push(yoga(
            "Budha-Aditya Yoga",
            "Solar",
            json!({
                "sign": SIGNS[c.sign("Sun")],
                "sun_degree": sun_deg,
                "mercury_degree": merc_deg,
                "mercury_combust": combust,
            }),
        ));
    }

    for (ref_name, ref_sign) in [("Lagna", c.lagna_sign), ("Moon", c.moon_sign)] {
        let tenth = (ref_sign + 9) % 12;
        let occupants = c.planets_in_sign(tenth);
        if !occupants.is_empty() && occupants.iter().all(|p| is_benefic(p)) {
            out.push(yoga(
                "Amala Yoga",
                "Solar",
                json!({"reference": ref_name, "tenth_sign": SIGNS[tenth], "benefics": occupants}),
            ));
        }
    }

    let mut vasumati: Vec<Value> = Vec::new();
    for (ref_name, ref_sign) in [("Lagna", c.lagna_sign), ("Moon", c.moon_sign)] {
        let hs: Vec<String> = c
            .order
            .iter()
            .filter(|n| is_benefic(n))
            .filter(|n| is_upachaya(Chart::house_from(c.sign(n), ref_sign)))
            .cloned()
            .collect();
        if hs.len() >= 2 {
            vasumati.push(json!({"reference": ref_name, "benefics": hs}));
        }
    }
    if !vasumati.is_empty() {
        out.push(yoga("Vasumati Yoga", "Solar", json!({"instances": vasumati})));
    }

    // Raja yogas
    let mut seen_raja: HashSet<String> = HashSet::new();
    for kh in [1usize, 4, 7, 10] {
        for th in [1usize, 5, 9] {
            let kl = c.lord_of_house(kh);
            let tl = c.lord_of_house(th);
            if kl == tl {
                continue;
            }
            let relation = if c.conjunct(kl, tl) {
                Some("conjunction")
            } else if c.mutual_aspect(kl, tl) {
                Some("mutual aspect")
            } else if c.exchange(kh, th) {
                Some("exchange")
            } else {
                None
            };
            if let Some(rel) = relation {
                let key = format!("{}-{}-{}", kh, th, rel);
                if seen_raja.insert(key) {
                    out.push(yoga(
                        &format!("Raja Yoga ({}H lord + {}H lord)", kh, th),
                        "Raja",
                        json!({
                            "kendra_house": kh, "kendra_lord": kl,
                            "trikona_house": th, "trikona_lord": tl,
                            "relation": rel,
                            "kendra_lord_house": c.house(kl),
                            "trikona_lord_house": c.house(tl),
                        }),
                    ));
                }
            }
        }
    }

    let l9 = c.lord_of_house(9);
    let l10 = c.lord_of_house(10);
    if l9 != l10 {
        let relation = if c.conjunct(l9, l10) {
            Some("conjunction")
        } else if c.mutual_aspect(l9, l10) {
            Some("mutual aspect")
        } else if c.exchange(9, 10) {
            Some("exchange")
        } else {
            None
        };
        if let Some(rel) = relation {
            out.push(yoga(
                "Dharma-Karmadhipati Yoga",
                "Raja",
                json!({
                    "9th_lord": l9, "10th_lord": l10, "relation": rel,
                    "9th_lord_house": c.house(l9), "10th_lord_house": c.house(l10),
                }),
            ));
        }
    }

    let dhana_pairs = [(2usize, 11usize), (2, 5), (2, 9), (11, 5), (11, 9), (5, 9)];
    let mut seen_dhana: HashSet<String> = HashSet::new();
    for (h1, h2) in dhana_pairs {
        let l1 = c.lord_of_house(h1);
        let l2 = c.lord_of_house(h2);
        if l1 == l2 {
            continue;
        }
        let relation = if c.conjunct(l1, l2) {
            Some("conjunction")
        } else if c.mutual_aspect(l1, l2) {
            Some("mutual aspect")
        } else if c.exchange(h1, h2) {
            Some("exchange")
        } else {
            None
        };
        if let Some(rel) = relation {
            let key = format!("{}-{}-{}", h1, h2, rel);
            if seen_dhana.insert(key) {
                out.push(yoga(
                    &format!("Dhana Yoga ({}H lord + {}H lord)", h1, h2),
                    "Dhana",
                    json!({
                        "house_1": h1, "lord_1": l1, "house_2": h2, "lord_2": l2,
                        "relation": rel,
                    }),
                ));
            }
        }
    }
    for (h1, h2) in [(2usize, 11usize), (11, 2), (5, 2), (5, 11), (9, 2), (9, 11)] {
        let lord = c.lord_of_house(h1);
        if c.house(lord) == h2 {
            out.push(yoga(
                &format!("Dhana Yoga ({}H lord in {}H)", h1, h2),
                "Dhana",
                json!({"lord": lord, "from_house": h1, "placed_in_house": h2}),
            ));
        }
    }

    let l9 = c.lord_of_house(9);
    if c.own_or_exalted(l9) && (is_kendra(c.house(l9)) || is_trikona(c.house(l9))) {
        out.push(yoga(
            "Lakshmi Yoga",
            "Wealth",
            json!({"9th_lord": l9, "house": c.house(l9), "dignity": c.dignity(l9)}),
        ));
    }

    let trio = ["Jupiter", "Venus", "Mercury"];
    if trio
        .iter()
        .all(|p| is_kendra(c.house(p)) || is_trikona(c.house(p)) || c.house(p) == 2)
    {
        if c.own_or_exalted("Jupiter") || c.dignity("Jupiter") == "Friendly sign" {
            out.push(yoga(
                "Saraswati Yoga",
                "Wealth",
                json!({
                    "jupiter_house": c.house("Jupiter"),
                    "venus_house": c.house("Venus"),
                    "mercury_house": c.house("Mercury"),
                    "jupiter_dignity": c.dignity("Jupiter"),
                }),
            ));
        }
    }

    for (h, yname) in [
        (6usize, "Harsha Yoga"),
        (8, "Sarala Yoga"),
        (12, "Vimala Yoga"),
    ] {
        let lord = c.lord_of_house(h);
        if is_dusthana(c.house(lord)) {
            out.push(yoga(
                yname,
                "Vipareeta Raja",
                json!({"house_lord": format!("{}H lord {}", h, lord), "placed_in_house": c.house(lord)}),
            ));
        }
    }

    for p in c.order.clone() {
        if !c.debilitated(&p) {
            continue;
        }
        let dispositor = SIGN_LORDS[c.sign(&p)];
        let mut reasons: Vec<String> = Vec::new();
        if is_kendra(c.house(dispositor)) {
            reasons.push(format!("dispositor {} in kendra from Lagna", dispositor));
        }
        if is_kendra(c.house_from_moon(c.sign(dispositor))) {
            reasons.push(format!("dispositor {} in kendra from Moon", dispositor));
        }
        let exalt_lord = SIGN_LORDS[exaltation(&p).unwrap_or(0)];
        if is_kendra(c.house(exalt_lord)) {
            reasons.push(format!("exaltation-sign lord {} in kendra", exalt_lord));
        }
        if c.conjunct(&p, dispositor) {
            reasons.push(format!("conjunct dispositor {}", dispositor));
        }
        if c.aspects(dispositor, &p) {
            reasons.push(format!("aspected by dispositor {}", dispositor));
        }
        if !reasons.is_empty() {
            out.push(yoga(
                &format!("Neecha Bhanga Raja Yoga ({})", p),
                "Neecha Bhanga",
                json!({
                    "planet": p, "sign": SIGNS[c.sign(&p)],
                    "dispositor": dispositor, "reasons": reasons,
                }),
            ));
        }
    }

    if c.conjunct("Jupiter", "Rahu") {
        out.push(yoga(
            "Guru Chandala Yoga",
            "Dosha",
            json!({"sign": SIGNS[c.sign("Jupiter")]}),
        ));
    }
    for luminary in ["Sun", "Moon"] {
        for node in ["Rahu", "Ketu"] {
            if c.conjunct(luminary, node) {
                out.push(yoga(
                    &format!("Grahan Dosha ({}-{})", luminary, node),
                    "Dosha",
                    json!({"sign": SIGNS[c.sign(luminary)]}),
                ));
            }
        }
    }
    if c.conjunct("Saturn", "Moon") {
        out.push(yoga(
            "Vish Yoga (Saturn-Moon)",
            "Dosha",
            json!({"sign": SIGNS[c.sign("Moon")]}),
        ));
    }
    if c.conjunct("Mars", "Rahu") {
        out.push(yoga(
            "Angarak Yoga (Mars-Rahu)",
            "Dosha",
            json!({"sign": SIGNS[c.sign("Mars")]}),
        ));
    }
    if c.conjunct("Saturn", "Rahu") {
        out.push(yoga(
            "Shrapit Yoga (Saturn-Rahu)",
            "Dosha",
            json!({"sign": SIGNS[c.sign("Saturn")]}),
        ));
    }
    if c.conjunct("Sun", "Saturn") {
        out.push(yoga(
            "Pitru Dosha (Sun-Saturn)",
            "Dosha",
            json!({"sign": SIGNS[c.sign("Sun")]}),
        ));
    } else {
        let ninth_sign = (c.lagna_sign + 8) % 12;
        let afflictors: Vec<&str> = ["Saturn", "Rahu", "Ketu"]
            .into_iter()
            .filter(|p| c.sign(p) == ninth_sign)
            .collect();
        if !afflictors.is_empty() {
            out.push(yoga(
                "Pitru Dosha (9th house affliction)",
                "Dosha",
                json!({"9th_sign": SIGNS[ninth_sign], "afflictors": afflictors}),
            ));
        }
    }

    let deg = c.moon_degree.rem_euclid(360.0);
    let mut gandanta = deg <= 1.0 || deg >= 359.0;
    for junction in [120.0, 240.0] {
        if (deg - junction).abs() <= 1.0 {
            gandanta = true;
        }
    }
    if gandanta {
        out.push(yoga(
            "Gandanta Moon",
            "Dosha",
            json!({
                "moon_degree": (deg * 1_000_000.0).round() / 1_000_000.0,
                "junction": "Pisces-Aries / Cancer-Leo / Scorpio-Sagittarius",
            }),
        ));
    }

    for p in c.order.clone() {
        if c.sign(&p) == *c.d9.get(&p).unwrap_or(&usize::MAX) {
            out.push(yoga(
                &format!("Vargottama {}", p),
                "Varga",
                json!({
                    "planet": p, "D1_sign": SIGNS[c.sign(&p)],
                    "D9_sign": SIGNS[*c.d9.get(&p).unwrap_or(&0)],
                }),
            ));
        }
    }

    for p in c.order.clone() {
        if c.planets
            .get(&p)
            .and_then(|v| v.get("is_combust"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            out.push(yoga(
                &format!("Combust {}", p),
                "State",
                json!({"planet": p, "sign": SIGNS[c.sign(&p)]}),
            ));
        }
        if c.planets
            .get(&p)
            .and_then(|v| v.get("is_retrograde"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            out.push(yoga(
                &format!("Retrograde {}", p),
                "State",
                json!({"planet": p, "sign": SIGNS[c.sign(&p)]}),
            ));
        }
    }

    out.extend(nabhasa(&c));

    // De-duplicate exact name + evidence
    let mut deduped: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for y in out {
        let name = y.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let ev = y.get("evidence").cloned().unwrap_or(Value::Null);
        let key = format!("{}|{}", name, serde_json::to_string(&ev).unwrap_or_default());
        if seen.insert(key) {
            deduped.push(y);
        }
    }

    let mut by_cat: Map<String, Value> = Map::new();
    for y in &deduped {
        let category = y
            .get("category")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let name = y.get("name").cloned().unwrap_or(Value::Null);
        match by_cat.get_mut(&category) {
            Some(Value::Array(arr)) => arr.push(name),
            _ => {
                by_cat.insert(category, Value::Array(vec![name]));
            }
        }
    }

    let mut planet_houses = Map::new();
    let mut planet_signs = Map::new();
    let mut planet_dignities = Map::new();
    for p in &c.order {
        planet_houses.insert(p.clone(), json!(c.house(p)));
        planet_signs.insert(p.clone(), json!(SIGNS[c.sign(p)]));
        planet_dignities.insert(p.clone(), json!(c.dignity(p)));
    }

    json!({
        "yogas": deduped,
        "count": deduped.len(),
        "by_category": by_cat,
        "chart_context": {
            "lagna": SIGNS[c.lagna_sign],
            "moon_sign": SIGNS[c.moon_sign],
            "moon_nakshatra_index": c.moon_nak_idx + 1,
            "sun_sign": SIGNS[c.sun_sign],
            "planet_houses": planet_houses,
            "planet_signs": planet_signs,
            "planet_dignities": planet_dignities,
        },
    })
}

pub fn ishta_devata(chart: &Value) -> Value {
    let j = chart.get("jaimini").cloned().unwrap_or_else(|| json!({}));
    let ak = j.get("atmakaraka").cloned().unwrap_or(Value::Null);
    let karakamsa = j
        .get("karakamsa_sign")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .rem_euclid(12) as usize;

    let mut d9: HashMap<&str, usize> = HashMap::new();
    for p in ALL_NINE.iter() {
        let v = chart
            .get("shodashvargas")
            .and_then(|s| s.get(*p))
            .and_then(|s| s.get("D9"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .rem_euclid(12) as usize;
        d9.insert(p, v);
    }
    let d9_lagna = chart
        .get("shodashvargas")
        .and_then(|s| s.get("Lagna"))
        .and_then(|s| s.get("D9"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .rem_euclid(12) as usize;

    let ishta_sign = (karakamsa + 11) % 12;
    let palana_sign = (karakamsa + 8) % 12;
    let kshetra_sign = (karakamsa + 3) % 12;
    let ishta_lord = SIGN_LORDS[ishta_sign];
    let palana_lord = SIGN_LORDS[palana_sign];
    let kshetra_lord = SIGN_LORDS[kshetra_sign];

    let in_sign = |sign: usize| -> Vec<&str> {
        ALL_NINE
            .iter()
            .copied()
            .filter(|p| d9.get(p) == Some(&sign))
            .collect()
    };

    let ak_degree = j
        .get("chara_karakas")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find(|k| {
                k.get("code").and_then(|c| c.as_str()) == Some("Atmakaraka")
            })
        })
        .and_then(|k| k.get("degree"))
        .cloned()
        .unwrap_or(Value::Null);

    let mut d9_positions = Map::new();
    for p in ALL_NINE.iter() {
        d9_positions.insert(p.to_string(), json!(SIGNS[*d9.get(p).unwrap_or(&0)]));
    }

    let ak_name = ak.as_str().unwrap_or("");
    json!({
        "atmakaraka": ak,
        "atmakaraka_degree": ak_degree,
        "karakamsa_sign": SIGNS[karakamsa],
        "karakamsa_sign_index": karakamsa,
        "d9_lagna": SIGNS[d9_lagna],
        "d9_positions": d9_positions,
        "ishta_devata": {
            "sign": SIGNS[ishta_sign],
            "sign_index": ishta_sign,
            "lord": ishta_lord,
            "planets_in_sign_d9": in_sign(ishta_sign),
            "primary_deity_by_lord": deity_by_planet(ishta_lord),
            "deity_by_sign": deity_by_sign(ishta_sign),
            "deity_by_atmakaraka": deity_by_planet(ak_name),
            "rule": "12th sign from Karakamsa; its lord and D9 occupants",
        },
        "palana_devata": {
            "sign": SIGNS[palana_sign],
            "sign_index": palana_sign,
            "lord": palana_lord,
            "planets_in_sign_d9": in_sign(palana_sign),
            "deity_by_lord": deity_by_planet(palana_lord),
            "rule": "9th sign from Karakamsa",
        },
        "kshetra_devata": {
            "sign": SIGNS[kshetra_sign],
            "sign_index": kshetra_sign,
            "lord": kshetra_lord,
            "planets_in_sign_d9": in_sign(kshetra_sign),
            "deity_by_lord": deity_by_planet(kshetra_lord),
            "rule": "4th sign from Karakamsa",
        },
    })
}
