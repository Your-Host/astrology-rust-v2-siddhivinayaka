//! Static reference tables used across the Vedic engine.

pub const SIGNS: [&str; 12] = [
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

pub const SIGN_LORDS: [&str; 12] = [
    "Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn",
    "Saturn", "Jupiter",
];

/// (name, lord, signs spanned)
pub const NAKSHATRAS: [(&str, &str, &str); 27] = [
    ("Ashwini", "Ketu", "Aries"),
    ("Bharani", "Venus", "Aries"),
    ("Krittika", "Sun", "Aries/Taurus"),
    ("Rohini", "Moon", "Taurus"),
    ("Mrigashira", "Mars", "Taurus/Gemini"),
    ("Ardra", "Rahu", "Gemini"),
    ("Punarvasu", "Jupiter", "Gemini/Cancer"),
    ("Pushya", "Saturn", "Cancer"),
    ("Ashlesha", "Mercury", "Cancer"),
    ("Magha", "Ketu", "Leo"),
    ("Purva Phalguni", "Venus", "Leo"),
    ("Uttara Phalguni", "Sun", "Leo/Virgo"),
    ("Hasta", "Moon", "Virgo"),
    ("Chitra", "Mars", "Virgo/Libra"),
    ("Swati", "Rahu", "Libra"),
    ("Vishakha", "Jupiter", "Libra/Scorpio"),
    ("Anuradha", "Saturn", "Scorpio"),
    ("Jyeshtha", "Mercury", "Scorpio"),
    ("Mula", "Ketu", "Sagittarius"),
    ("Purva Ashadha", "Venus", "Sagittarius"),
    ("Uttara Ashadha", "Sun", "Sagittarius/Capricorn"),
    ("Shravana", "Moon", "Capricorn"),
    ("Dhanishta", "Mars", "Capricorn/Aquarius"),
    ("Shatabhisha", "Rahu", "Aquarius"),
    ("Purva Bhadrapada", "Jupiter", "Aquarius/Pisces"),
    ("Uttara Bhadrapada", "Saturn", "Pisces"),
    ("Revati", "Mercury", "Pisces"),
];

pub const VIMSHOTTARI_LORDS: [&str; 9] = [
    "Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury",
];

pub const KP_SUB_LORDS_ORDER: [&str; 9] = [
    "Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury",
];

pub const YOGINI_NAMES: [&str; 8] = [
    "Mangala", "Pingala", "Dhanya", "Bhramari", "Bhadrika", "Ulka", "Siddha", "Sankata",
];
pub const YOGINI_YEARS: [i32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
pub const YOGINI_LORDS: [&str; 8] = [
    "Moon", "Sun", "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu",
];

pub const TITHI_NAMES: [&str; 30] = [
    "Pratipada", "Dwitiya", "Tritiya", "Chaturthi", "Panchami", "Shashthi", "Saptami", "Ashtami",
    "Navami", "Dashami", "Ekadashi", "Dwadashi", "Trayodashi", "Chaturdashi", "Purnima", "Pratipada",
    "Dwitiya", "Tritiya", "Chaturthi", "Panchami", "Shashthi", "Saptami", "Ashtami", "Navami",
    "Dashami", "Ekadashi", "Dwadashi", "Trayodashi", "Chaturdashi", "Amavasya",
];

pub const YOGA_NAMES: [&str; 27] = [
    "Vishkambha", "Priti", "Ayushman", "Saubhagya", "Shobhana", "Atiganda", "Sukarma", "Dhriti",
    "Shoola", "Ganda", "Vriddhi", "Dhruva", "Vyaghata", "Harshana", "Vajra", "Siddhi", "Vyatipata",
    "Variyana", "Parigha", "Shiva", "Siddha", "Sadhya", "Shubha", "Shukla", "Brahma", "Indra",
    "Vaidhriti",
];

pub const KARANA_NAMES: [&str; 11] = [
    "Bava", "Balava", "Kaulava", "Taitila", "Gara", "Vanija", "Vishti (Bhadra)", "Shakuni",
    "Chatushpada", "Naga", "Kintughna",
];

pub const VARAS: [&str; 7] = [
    "Ravivara (Sunday)",
    "Somavara (Monday)",
    "Mangalavara (Tuesday)",
    "Budhavara (Wednesday)",
    "Guruvara (Thursday)",
    "Shukravara (Friday)",
    "Shanivara (Saturday)",
];
pub const VARA_LORDS: [&str; 7] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
];

/// (yoni, gana, nadi)
pub const AVKAHADA_NAK_DATA: [(&str, &str, &str); 27] = [
    ("Ashwa (Horse)", "Deva", "Aadi"),
    ("Gaja (Elephant)", "Manushya", "Madhya"),
    ("Mesha (Sheep)", "Rakshasa", "Antya"),
    ("Sarpa (Serpent)", "Manushya", "Antya"),
    ("Sarpa (Serpent)", "Deva", "Madhya"),
    ("Shwana (Dog)", "Manushya", "Aadi"),
    ("Marjara (Cat)", "Deva", "Aadi"),
    ("Mesha (Goat)", "Deva", "Madhya"),
    ("Marjara (Cat)", "Rakshasa", "Antya"),
    ("Mushaka (Rat)", "Rakshasa", "Antya"),
    ("Mushaka (Rat)", "Manushya", "Madhya"),
    ("Gau (Cow)", "Manushya", "Aadi"),
    ("Mahisha (Buffalo)", "Deva", "Aadi"),
    ("Vyaghra (Tiger)", "Rakshasa", "Madhya"),
    ("Mahisha (Buffalo)", "Deva", "Antya"),
    ("Vyaghra (Tiger)", "Rakshasa", "Antya"),
    ("Mriga (Deer)", "Deva", "Madhya"),
    ("Mriga (Deer)", "Rakshasa", "Aadi"),
    ("Shwana (Dog)", "Rakshasa", "Aadi"),
    ("Vanara (Monkey)", "Manushya", "Madhya"),
    ("Nakula (Mongoose)", "Manushya", "Antya"),
    ("Vanara (Monkey)", "Deva", "Antya"),
    ("Simha (Lion)", "Rakshasa", "Madhya"),
    ("Ashwa (Horse)", "Rakshasa", "Aadi"),
    ("Simha (Lion)", "Manushya", "Aadi"),
    ("Gau (Cow)", "Manushya", "Madhya"),
    ("Gaja (Elephant)", "Deva", "Antya"),
];

pub const SIGN_VARNA: [&str; 12] = [
    "Kshatriya", "Vaishya", "Shudra", "Brahmin", "Kshatriya", "Vaishya", "Shudra", "Brahmin",
    "Kshatriya", "Vaishya", "Shudra", "Brahmin",
];

pub const SIGN_TATVA: [&str; 12] = [
    "Agni (Fire)",
    "Prithvi (Earth)",
    "Vayu (Air)",
    "Jala (Water)",
    "Agni (Fire)",
    "Prithvi (Earth)",
    "Vayu (Air)",
    "Jala (Water)",
    "Agni (Fire)",
    "Prithvi (Earth)",
    "Vayu (Air)",
    "Jala (Water)",
];

pub const SIGN_VASHYA: [&str; 12] = [
    "Chatushpada (Quadruped)",
    "Chatushpada (Quadruped)",
    "Manava (Human / Biped)",
    "Jalachara (Water-dweller)",
    "Vanachara (Wild / Lion)",
    "Manava (Human / Biped)",
    "Manava (Human / Biped)",
    "Keeta (Insect / Scorpion)",
    "Manava (Human / Centaur)",
    "Jalachara (Water-dweller)",
    "Manava (Human / Biped)",
    "Jalachara (Water-dweller)",
];

/// Ashtakavarga lucky houses, donor order Sun..Saturn, Lagna.
pub const ASHTAKVARGA_RULES: [[&[usize]; 8]; 7] = [
    [
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 6, 10, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 5, 6, 9, 10, 11, 12],
        &[5, 6, 9, 11],
        &[6, 7, 12],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 4, 6, 10, 11, 12],
    ],
    [
        &[3, 6, 7, 8, 10, 11],
        &[1, 3, 6, 7, 10, 11],
        &[2, 3, 5, 6, 9, 10, 11],
        &[1, 3, 4, 5, 7, 8, 10, 11],
        &[1, 4, 7, 8, 10, 11, 12],
        &[3, 4, 5, 7, 9, 10, 11],
        &[3, 5, 6, 11],
        &[3, 6, 10, 11],
    ],
    [
        &[3, 5, 6, 10, 11],
        &[3, 6, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 5, 6, 11],
        &[6, 10, 11, 12],
        &[6, 8, 11, 12],
        &[1, 4, 7, 8, 9, 10, 11],
        &[1, 3, 6, 10, 11],
    ],
    [
        &[5, 6, 9, 11, 12],
        &[2, 4, 6, 8, 10, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[1, 3, 5, 6, 9, 10, 11, 12],
        &[6, 8, 11, 12],
        &[1, 2, 3, 4, 5, 8, 9, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[1, 2, 4, 6, 8, 10, 11],
    ],
    [
        &[1, 2, 3, 4, 7, 8, 9, 10, 11],
        &[2, 5, 7, 9, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[1, 2, 4, 5, 6, 9, 10, 11],
        &[1, 2, 3, 4, 7, 8, 10, 11],
        &[2, 5, 6, 9, 10, 11],
        &[3, 5, 6, 12],
        &[1, 2, 4, 5, 6, 7, 9, 10, 11],
    ],
    [
        &[8, 11, 12],
        &[1, 2, 3, 4, 5, 8, 9, 11, 12],
        &[3, 4, 6, 9, 11, 12],
        &[3, 5, 6, 9, 11],
        &[5, 8, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9, 10, 11],
        &[3, 4, 5, 8, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9, 11],
    ],
    [
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 6, 11],
        &[3, 5, 6, 10, 11, 12],
        &[6, 8, 9, 10, 11, 12],
        &[5, 6, 11, 12],
        &[6, 11, 12],
        &[3, 5, 6, 11],
        &[1, 3, 4, 6, 10, 11],
    ],
];

pub const SEVEN_PLANETS: [&str; 7] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
];
pub const ALL_NINE: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];
pub const ALL_BODIES_10: [&str; 10] = [
    "Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

pub const GOCHARA_FAVOURABLE: [(&str, &[usize]); 9] = [
    ("Sun", &[3, 6, 10, 11]),
    ("Moon", &[1, 3, 6, 7, 10, 11]),
    ("Mars", &[3, 6, 11]),
    ("Mercury", &[2, 4, 6, 8, 10, 11]),
    ("Jupiter", &[2, 5, 7, 9, 11]),
    ("Venus", &[1, 2, 3, 4, 5, 8, 9, 11, 12]),
    ("Saturn", &[3, 6, 11]),
    ("Rahu", &[3, 6, 11]),
    ("Ketu", &[3, 6, 11]),
];

pub const UPAGRAHA_TIME_LORDS: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];

pub const CHOGHADIYA_ORDER: [&str; 7] = ["Udveg", "Char", "Labh", "Amrit", "Kaal", "Shubh", "Rog"];
pub const CHOGHADIYA_DAY_START: [usize; 7] = [0, 3, 6, 2, 5, 1, 4];
pub const HORA_ORDER: [&str; 7] = ["Sun", "Venus", "Mercury", "Moon", "Saturn", "Jupiter", "Mars"];
pub const RAHU_SEGMENT: [usize; 7] = [8, 2, 7, 5, 6, 4, 3];
pub const YAMA_SEGMENT: [usize; 7] = [5, 4, 3, 2, 1, 7, 6];
pub const GULIKA_SEGMENT: [usize; 7] = [7, 6, 5, 4, 3, 2, 1];

pub const ASHTOTTARI_ORDER: [&str; 8] = [
    "Sun", "Moon", "Mars", "Mercury", "Saturn", "Jupiter", "Rahu", "Venus",
];
pub const ASHTOTTARI_GROUPS: [(usize, usize, &str); 8] = [
    (0, 4, "Sun"),
    (4, 3, "Moon"),
    (7, 4, "Mars"),
    (11, 3, "Mercury"),
    (14, 3, "Saturn"),
    (17, 3, "Jupiter"),
    (19, 4, "Rahu"),
    (24, 3, "Venus"),
];

pub fn vimshottari_years(lord: &str) -> f64 {
    match lord {
        "Ketu" => 7.0,
        "Venus" => 20.0,
        "Sun" => 6.0,
        "Moon" => 10.0,
        "Mars" => 7.0,
        "Rahu" => 18.0,
        "Jupiter" => 16.0,
        "Saturn" => 19.0,
        "Mercury" => 17.0,
        _ => 0.0,
    }
}

pub fn ashtottari_years(lord: &str) -> f64 {
    match lord {
        "Sun" => 6.0,
        "Moon" => 15.0,
        "Mars" => 8.0,
        "Mercury" => 17.0,
        "Saturn" => 10.0,
        "Jupiter" => 19.0,
        "Rahu" => 12.0,
        "Venus" => 21.0,
        _ => 0.0,
    }
}

pub fn planet_exaltation(p: &str) -> (usize, f64) {
    match p {
        "Sun" => (0, 10.0),
        "Moon" => (1, 3.0),
        "Mars" => (9, 28.0),
        "Mercury" => (5, 15.0),
        "Jupiter" => (3, 5.0),
        "Venus" => (11, 27.0),
        "Saturn" => (6, 20.0),
        "Rahu" => (1, 20.0),
        "Ketu" => (7, 20.0),
        _ => (0, 0.0),
    }
}

pub fn planet_debilitation(p: &str) -> (usize, f64) {
    match p {
        "Sun" => (6, 10.0),
        "Moon" => (7, 3.0),
        "Mars" => (3, 28.0),
        "Mercury" => (11, 15.0),
        "Jupiter" => (9, 5.0),
        "Venus" => (5, 27.0),
        "Saturn" => (0, 20.0),
        "Rahu" => (7, 20.0),
        "Ketu" => (1, 20.0),
        _ => (0, 0.0),
    }
}

/// (friends, neutrals, enemies)
pub fn naisargika_friendship(p: &str) -> (&'static [&'static str], &'static [&'static str], &'static [&'static str]) {
    match p {
        "Sun" => (&["Moon", "Mars", "Jupiter"], &["Mercury"], &["Venus", "Saturn"]),
        "Moon" => (&["Sun", "Mercury"], &["Mars", "Jupiter", "Venus", "Saturn"], &[]),
        "Mars" => (&["Sun", "Moon", "Jupiter"], &["Venus", "Saturn"], &["Mercury"]),
        "Mercury" => (&["Sun", "Venus"], &["Mars", "Jupiter", "Saturn"], &["Moon"]),
        "Jupiter" => (&["Sun", "Moon", "Mars"], &["Saturn"], &["Mercury", "Venus"]),
        "Venus" => (&["Mercury", "Saturn"], &["Mars", "Jupiter"], &["Sun", "Moon"]),
        "Saturn" => (&["Mercury", "Venus"], &["Jupiter"], &["Sun", "Moon", "Mars"]),
        _ => (&[], &[], &[]),
    }
}

pub fn sign_short(i: usize) -> &'static str {
    SIGNS[i].split(' ').next().unwrap_or(SIGNS[i])
}

pub fn short_sign_name(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

pub fn ghatak_row(sign: usize) -> serde_json::Value {
    let v = match sign {
        0 => ("Sunday", "Karthika", "1, 6, 11", "Magha", "Aries", "1st", "Bava", "Vishkambha", "Aries", "Saturn, Rahu"),
        1 => ("Saturday", "Margashirsha", "5, 10, 15", "Hasta", "Taurus", "2nd", "Taitila", "Atiganda", "Virgo", "Jupiter, Mars"),
        2 => ("Monday", "Pausha", "2, 7, 12", "Swati", "Cancer", "3rd", "Kaulava", "Sukarma", "Aquarius", "Sun, Mars"),
        3 => ("Wednesday", "Magha", "2, 7, 12", "Anuradha", "Leo", "2nd", "Gara", "Dhriti", "Leo / Virgo", "Saturn, Mercury"),
        4 => ("Thursday", "Phalguna", "4, 9, 14", "Mula", "Virgo", "1st", "Vanija", "Shoola", "Capricorn", "Venus, Saturn"),
        5 => ("Saturday", "Chaitra", "5, 10, 15", "Shravana", "Libra", "2nd", "Vishti", "Ganda", "Pisces", "Mars, Moon"),
        6 => ("Thursday", "Vaishakha", "4, 9, 14", "Shatabhisha", "Scorpio", "3rd", "Bava", "Vriddhi", "Sagittarius", "Sun, Jupiter"),
        7 => ("Friday", "Jyeshtha", "1, 6, 11", "Revati", "Sagittarius", "4th", "Balava", "Dhruva", "Taurus", "Mercury, Venus"),
        8 => ("Friday", "Ashadha", "2, 7, 12", "Bharani", "Capricorn", "1st", "Kaulava", "Vyaghata", "Gemini", "Saturn, Rahu"),
        9 => ("Tuesday", "Shravana", "3, 8, 13", "Rohini", "Aquarius", "2nd", "Taitila", "Harshana", "Cancer", "Mars, Jupiter"),
        10 => ("Thursday", "Bhadrapada", "4, 9, 14", "Ardra", "Pisces", "3rd", "Gara", "Vajra", "Scorpio", "Sun, Moon"),
        _ => ("Friday", "Ashwina", "5, 10, 15", "Ashlesha", "Gemini", "4th", "Vanija", "Siddhi", "Libra", "Mercury, Venus"),
    };
    serde_json::json!({
        "bad_day": v.0, "bad_month": v.1, "bad_tithi": v.2, "bad_nak": v.3,
        "bad_lagna": v.4, "bad_prahar": v.5, "bad_karan": v.6, "bad_yoga": v.7,
        "bad_rasi": v.8, "bad_planets": v.9,
    })
}
