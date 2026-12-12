//! Axum HTTP server implementing the Flask route surface (Milan/numerology excluded).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::NaiveDateTime;
use serde_json::{json, Map, Value};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

use crate::engine::dob_only;
use crate::engine::horoscope::compute_chart;
use crate::report;
use crate::engine::yogas;

#[derive(Clone)]
pub struct AppState {
    base: Arc<PathBuf>,
    lock: Arc<Mutex<()>>,
}

impl AppState {
    pub fn new(base: PathBuf) -> Self {
        Self {
            base: Arc::new(base),
            lock: Arc::new(Mutex::new(())),
        }
    }

    fn profiles_path(&self) -> PathBuf {
        self.base.join("profiles.json")
    }

    fn profiles_bak(&self) -> PathBuf {
        self.base.join("profiles.json.bak")
    }
}

pub fn base_dir() -> PathBuf {
    if let Ok(v) = std::env::var("VORTEX2_BASE") {
        return PathBuf::from(v);
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or(manifest)
}

fn bad(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({"success": false, "error": msg.into()}))).into_response()
}

fn parse_body(bytes: Bytes) -> Value {
    if bytes.is_empty() {
        return json!({});
    }
    serde_json::from_slice::<Value>(&bytes).unwrap_or_else(|_| json!({}))
}

fn round(x: f64, n: i32) -> f64 {
    let p = 10f64.powi(n);
    (x * p).round() / p
}

fn load_profiles(state: &AppState) -> Result<Vec<Value>, String> {
    let path = state.profiles_path();
    if path.exists() {
        let parsed = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok());
        if let Some(Value::Array(items)) = parsed {
            return Ok(items);
        }
        // Corrupt main file: try backup before failing.
        if let Some(Value::Array(items)) = std::fs::read_to_string(state.profiles_bak())
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        {
            return Ok(items);
        }
        return Err("Corrupt profiles file and backup unreadable.".to_string());
    }
    Ok(Vec::new())
}

fn save_profiles(state: &AppState, profiles: &[Value]) -> Result<(), String> {
    let file = state.profiles_path();
    let bak = state.profiles_bak();
    if file.exists() {
        let _ = std::fs::copy(&file, &bak);
    }
    let payload = serde_json::to_string_pretty(&Value::Array(profiles.to_vec()))
        .map_err(|e| e.to_string())?;
    let tmp = state.base.join("profiles.json.tmp");
    let mut last = String::new();
    for _ in 0..6 {
        match std::fs::write(&tmp, payload.as_bytes()) {
            Ok(()) => match std::fs::rename(&tmp, &file) {
                Ok(()) => return Ok(()),
                Err(e) => last = e.to_string(),
            },
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    Err(last)
}

fn find_profile<'a>(profiles: &'a [Value], id: &str) -> Option<&'a Value> {
    profiles
        .iter()
        .find(|p| p.get("id").and_then(|v| v.as_str()) == Some(id))
}

fn parse_local(date_str: &str, time_str: &str) -> Option<NaiveDateTime> {
    let d: Vec<i64> = date_str
        .split('-')
        .map(|x| x.trim().parse::<i64>().unwrap_or(i64::MIN))
        .collect();
    if d.len() != 3 || !(1000..=3000).contains(&d[0]) {
        return None;
    }
    let t: Vec<i64> = time_str
        .split(':')
        .map(|x| x.trim().parse::<i64>().unwrap_or(i64::MIN))
        .collect();
    if t.len() < 2 || t.len() > 3 {
        return None;
    }
    if !(0..=23).contains(&t[0]) || !(0..=59).contains(&t[1]) {
        return None;
    }
    let sec = if t.len() == 3 { t[2] } else { 0 };
    if !(0..=59).contains(&sec) {
        return None;
    }
    let date = chrono::NaiveDate::from_ymd_opt(d[0] as i32, d[1] as u32, d[2] as u32)?;
    date.and_hms_opt(t[0] as u32, t[1] as u32, sec as u32)
}

fn calculate_for_profile(profile: &Value, target_year: i32) -> Result<Value, String> {
    let lat = profile
        .get("latitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(22.5726);
    let lon = profile
        .get("longitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(88.3639);
    let tz = profile
        .get("timezone")
        .and_then(|v| v.as_f64())
        .or_else(|| profile.get("tz_offset").and_then(|v| v.as_f64()))
        .unwrap_or(5.5);
    let date = profile
        .get("date")
        .and_then(|v| v.as_str())
        .unwrap_or("2008-04-13");
    if profile
        .get("time_unknown")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return dob_only::calculate_dob_only(date, lat, lon, tz);
    }
    let time = profile
        .get("time")
        .and_then(|v| v.as_str())
        .unwrap_or("06:35");
    let dt = parse_local(date, time).ok_or_else(|| "Malformed date or time.".to_string())?;
    compute_chart(dt, lat, lon, target_year, tz)
}

fn safe_md_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_().".contains(*c))
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == ' ' || c == '.').to_string();
    let base = if cleaned.is_empty() {
        "profile".to_string()
    } else {
        cleaned
    };
    format!("{}.md", base)
}

/// Resolve a user-supplied export folder strictly inside `base`.
///
/// The path is normalized lexically (both `/` and `\` count as separators so the
/// check behaves the same on Windows, Linux and Android) and rejected if it is
/// absolute or if any `..` component would climb above `base`.
fn resolve_inside_base(base: &std::path::Path, folder_name: &str) -> Option<std::path::PathBuf> {
    let mut out = std::path::PathBuf::from(base);
    let mut depth = 0usize;
    for part in folder_name.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                out.pop();
            }
            other => {
                if other.contains(':') {
                    return None;
                }
                out.push(other);
                depth += 1;
            }
        }
    }
    if out.starts_with(base) {
        Some(out)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn index(State(state): State<AppState>) -> Response {
    let path = state.base.join("templates").join("index.html");
    match tokio::fs::read_to_string(&path).await {
        Ok(html) => Html(html).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to read {}: {}", path.display(), e),
        )
            .into_response(),
    }
}

async fn profiles_raw(State(state): State<AppState>) -> Response {
    match tokio::fs::read_to_string(state.profiles_path()).await {
        Ok(s) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            s,
        )
            .into_response(),
        Err(_) => Json(json!([])).into_response(),
    }
}

async fn get_profiles(State(state): State<AppState>) -> Response {
    let _guard = state.lock.lock().unwrap();
    match load_profiles(&state) {
        Ok(profiles) => Json(json!({"success": true, "profiles": profiles})).into_response(),
        Err(_) => bad(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to read profiles database.",
        ),
    }
}

async fn post_profile(State(state): State<AppState>, body: Bytes) -> Response {
    let data = parse_body(body);
    if !data.is_object() || data.as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return bad(StatusCode::BAD_REQUEST, "Invalid JSON payload");
    }

    let name = data
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let date_str = data
        .get("date")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let time_str = data
        .get("time")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let time_unknown = data
        .get("time_unknown")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if name.is_empty() || date_str.is_empty() || (time_str.is_empty() && !time_unknown) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Name, date, and time are required (unless birth time is unknown).",
        );
    }

    let lat_v = data
        .get("latitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(22.5726);
    let lon_v = data
        .get("longitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(88.3639);
    let tz_v = data
        .get("timezone")
        .and_then(|v| v.as_f64())
        .unwrap_or(5.5);
    if !(-90.0..=90.0).contains(&lat_v) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Latitude must be between -90 and 90 degrees.",
        );
    }
    if !(-180.0..=180.0).contains(&lon_v) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Longitude must be between -180 and 180 degrees.",
        );
    }
    if !(-12.0..=14.0).contains(&tz_v) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Timezone offset must be between -12 and 14 hours.",
        );
    }
    // Validate date and (unless unknown) time.
    let dparts: Vec<i64> = date_str
        .split('-')
        .map(|x| x.trim().parse::<i64>().unwrap_or(i64::MIN))
        .collect();
    let date_ok = dparts.len() == 3
        && chrono::NaiveDate::from_ymd_opt(dparts[0] as i32, dparts[1] as u32, dparts[2] as u32)
            .is_some();
    if !date_ok {
        return bad(
            StatusCode::BAD_REQUEST,
            "Malformed date (YYYY-MM-DD) or time (HH:MM or HH:MM:SS).",
        );
    }
    if !time_unknown {
        if parse_local(&date_str, &time_str).is_none() {
            return bad(
                StatusCode::BAD_REQUEST,
                "Malformed date (YYYY-MM-DD) or time (HH:MM or HH:MM:SS).",
            );
        }
    }

    let allowed = [
        "id",
        "name",
        "date",
        "time",
        "city",
        "country",
        "latitude",
        "longitude",
        "timezone",
        "tz_offset",
        "notes",
        "gender",
        "time_unknown",
    ];
    let mut clean = Map::new();
    if let Some(obj) = data.as_object() {
        for k in allowed {
            if let Some(v) = obj.get(k) {
                clean.insert(k.to_string(), v.clone());
            }
        }
    }
    clean.insert("time_unknown".into(), json!(time_unknown));
    if time_unknown {
        clean.insert("time".into(), json!(""));
    }
    clean.insert("latitude".into(), json!(lat_v));
    clean.insert("longitude".into(), json!(lon_v));
    clean.insert("timezone".into(), json!(tz_v));

    let _guard = state.lock.lock().unwrap();
    let mut profiles = match load_profiles(&state) {
        Ok(p) => p,
        Err(_) => {
            return bad(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to read profiles database.",
            )
        }
    };

    let mut data = Value::Object(clean);
    let mut profile_id = data
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_default();
    if profile_id.is_empty() {
        let hex = uuid::Uuid::new_v4().simple().to_string();
        profile_id = format!("profile-{}", &hex[..12]);
        data["id"] = json!(profile_id);
        profiles.push(data.clone());
    } else {
        let mut found = false;
        for p in profiles.iter_mut() {
            if p.get("id").and_then(|v| v.as_str()) == Some(profile_id.as_str()) {
                *p = data.clone();
                found = true;
                break;
            }
        }
        if !found {
            profiles.push(data.clone());
        }
    }

    match save_profiles(&state, &profiles) {
        Ok(()) => Json(json!({
            "success": true,
            "profile": data,
            "profiles": profiles,
        }))
        .into_response(),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Failed to save profile."),
    }
}

async fn delete_profile(
    State(state): State<AppState>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    let _guard = state.lock.lock().unwrap();
    let profiles = match load_profiles(&state) {
        Ok(p) => p,
        Err(_) => {
            return bad(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to read profiles database.",
            )
        }
    };
    let before = profiles.len();
    let remaining: Vec<Value> = profiles
        .into_iter()
        .filter(|p| p.get("id").and_then(|v| v.as_str()) != Some(profile_id.as_str()))
        .collect();
    if remaining.len() == before {
        return bad(StatusCode::NOT_FOUND, "Profile not found.");
    }
    match save_profiles(&state, &remaining) {
        Ok(()) => Json(json!({"success": true, "profiles": remaining})).into_response(),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete profile."),
    }
}

async fn calculate(State(_state): State<AppState>, body: Bytes) -> Response {
    let data = parse_body(body);
    let date_str = data
        .get("date")
        .and_then(|v| v.as_str())
        .unwrap_or("2008-04-13")
        .trim()
        .to_string();
    let time_str = data
        .get("time")
        .and_then(|v| v.as_str())
        .unwrap_or("06:35")
        .trim()
        .to_string();
    let lat = data
        .get("latitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(22.5726);
    let lon = data
        .get("longitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(88.3639);
    let tz_offset = data
        .get("timezone")
        .and_then(|v| v.as_f64())
        .or_else(|| data.get("tz_offset").and_then(|v| v.as_f64()))
        .unwrap_or(5.5);
    let target_year = data
        .get("target_year")
        .and_then(|v| v.as_i64())
        .unwrap_or(2026) as i32;

    if !(-90.0..=90.0).contains(&lat) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Latitude must be between -90 and 90 degrees.",
        );
    }
    if !(-180.0..=180.0).contains(&lon) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Longitude must be between -180 and 180 degrees.",
        );
    }
    if !(-12.0..=14.0).contains(&tz_offset) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Timezone offset must be between -12 and 14 hours.",
        );
    }
    if !(1000..=3000).contains(&target_year) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Target year must be between 1000 and 3000.",
        );
    }
    let dt = match parse_local(&date_str, &time_str) {
        Some(d) => d,
        None => {
            return bad(
                StatusCode::BAD_REQUEST,
                "Malformed date (YYYY-MM-DD) or time (HH:MM or HH:MM:SS).",
            )
        }
    };

    let result = tokio::task::spawn_blocking(move || compute_chart(dt, lat, lon, target_year, tz_offset))
        .await;
    match result {
        Ok(Ok(clean)) => Json(json!({"success": true, "data": clean})).into_response(),
        Ok(Err(e)) => bad(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Calculation error: {}", e),
        ),
        Err(_) => bad(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Calculation error encountered. Please check input parameters.",
        ),
    }
}

async fn calculate_dob_only_api(State(_state): State<AppState>, body: Bytes) -> Response {
    let data = parse_body(body);
    let date_str = data
        .get("date")
        .and_then(|v| v.as_str())
        .unwrap_or("2008-04-13")
        .trim()
        .to_string();
    let lat = data
        .get("latitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(22.5726);
    let lon = data
        .get("longitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(88.3639);
    let tz_offset = data
        .get("timezone")
        .and_then(|v| v.as_f64())
        .or_else(|| data.get("tz_offset").and_then(|v| v.as_f64()))
        .unwrap_or(5.5);
    if !(-90.0..=90.0).contains(&lat) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Latitude must be between -90 and 90 degrees.",
        );
    }
    if !(-180.0..=180.0).contains(&lon) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Longitude must be between -180 and 180 degrees.",
        );
    }
    if !(-12.0..=14.0).contains(&tz_offset) {
        return bad(
            StatusCode::BAD_REQUEST,
            "Timezone offset must be between -12 and 14 hours.",
        );
    }

    let (name, gender, city) = (
        data.get("name").and_then(|v| v.as_str()).unwrap_or("Unnamed").to_string(),
        data.get("gender").and_then(|v| v.as_str()).unwrap_or("-").to_string(),
        data.get("city").and_then(|v| v.as_str()).unwrap_or("-").to_string(),
    );

    let computed = tokio::task::spawn_blocking(move || {
        dob_only::calculate_dob_only(&date_str, lat, lon, tz_offset)
    })
    .await;
    match computed {
        Ok(Ok(result)) => {
            let pseudo = json!({
                "name": name,
                "gender": gender,
                "city": city,
                "date": data.get("date").and_then(|v| v.as_str()).unwrap_or(""),
                "latitude": lat,
                "longitude": lon,
                "timezone": tz_offset,
                "time_unknown": true,
            });
            let markdown = dob_only::build_export_text(&pseudo, &result);
            Json(json!({"success": true, "data": result, "markdown": markdown})).into_response()
        }
        Ok(Err(e)) => bad(StatusCode::BAD_REQUEST, e),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "DOB-only calculation failed."),
    }
}

async fn calculate_default(State(state): State<AppState>) -> Response {
    let profiles = {
        let _guard = state.lock.lock().unwrap();
        match load_profiles(&state) {
            Ok(p) => p,
            Err(_) => {
                return bad(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to read profiles database.",
                )
            }
        }
    };
    let profile = find_profile(&profiles, "profile-default")
        .or_else(|| profiles.first())
        .cloned();
    let profile = match profile {
        Some(p) => p,
        None => return bad(StatusCode::NOT_FOUND, "No profiles available."),
    };
    let profile_for_calc = profile.clone();
    match tokio::task::spawn_blocking(move || calculate_for_profile(&profile_for_calc, 2026)).await {
        Ok(Ok(data)) => Json(json!({"success": true, "profile": profile, "data": data})).into_response(),
        Ok(Err(e)) => bad(StatusCode::INTERNAL_SERVER_ERROR, format!("Default calculation failed: {}", e)),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Default calculation failed."),
    }
}

async fn profile_chart(
    State(state): State<AppState>,
    AxumPath(profile_id): AxumPath<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let target_year = match params.get("target_year") {
        Some(s) => match s.parse::<i32>() {
            Ok(v) => v,
            Err(_) => return bad(StatusCode::BAD_REQUEST, "Invalid target_year."),
        },
        None => 2026,
    };
    let profile = {
        let _guard = state.lock.lock().unwrap();
        match load_profiles(&state) {
            Ok(p) => find_profile(&p, &profile_id).cloned(),
            Err(_) => {
                return bad(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to read profiles database.",
                )
            }
        }
    };
    let profile = match profile {
        Some(p) => p,
        None => return bad(StatusCode::NOT_FOUND, "Profile not found."),
    };
    let profile_for_calc = profile.clone();
    match tokio::task::spawn_blocking(move || calculate_for_profile(&profile_for_calc, target_year)).await {
        Ok(Ok(data)) => Json(json!({"success": true, "profile": profile, "data": data})).into_response(),
        Ok(Err(e)) => bad(StatusCode::INTERNAL_SERVER_ERROR, format!("Chart failed: {}", e)),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Chart failed."),
    }
}

async fn profile_yogas(
    State(state): State<AppState>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    let profile = {
        let _guard = state.lock.lock().unwrap();
        match load_profiles(&state) {
            Ok(p) => find_profile(&p, &profile_id).cloned(),
            Err(_) => {
                return bad(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to read profiles database.",
                )
            }
        }
    };
    let profile = match profile {
        Some(p) => p,
        None => return bad(StatusCode::NOT_FOUND, "Profile not found."),
    };
    if profile
        .get("time_unknown")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return bad(
            StatusCode::BAD_REQUEST,
            "Yogas require the birth time (houses and Lagna).",
        );
    }
    let computed = tokio::task::spawn_blocking({
        let profile = profile.clone();
        move || {
            let data = calculate_for_profile(&profile, 2026)?;
            let mut result = yogas::detect_yogas(&data);
            if let Value::Object(ref mut map) = result {
                map.insert("ishta_devata".into(), yogas::ishta_devata(&data));
            }
            Ok::<Value, String>(result)
        }
    })
    .await;
    match computed {
        Ok(Ok(result)) => {
            let mut out = match result {
                Value::Object(m) => m,
                _ => Map::new(),
            };
            let mut payload = Map::new();
            payload.insert("success".into(), json!(true));
            payload.insert("profile".into(), profile);
            for (k, v) in std::mem::take(&mut out) {
                payload.insert(k, v);
            }
            Json(Value::Object(payload)).into_response()
        }
        Ok(Err(e)) => bad(StatusCode::INTERNAL_SERVER_ERROR, format!("Yogas failed: {}", e)),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Yogas failed."),
    }
}

async fn profile_report_md(
    State(state): State<AppState>,
    AxumPath(profile_id): AxumPath<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let target_year = match params.get("target_year") {
        Some(s) => match s.parse::<i32>() {
            Ok(v) => v,
            Err(_) => return bad(StatusCode::BAD_REQUEST, "Invalid target_year."),
        },
        None => 2026,
    };
    let profile = {
        let _guard = state.lock.lock().unwrap();
        match load_profiles(&state) {
            Ok(p) => find_profile(&p, &profile_id).cloned(),
            Err(_) => {
                return bad(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to read profiles database.",
                )
            }
        }
    };
    let profile = match profile {
        Some(p) => p,
        None => return bad(StatusCode::NOT_FOUND, "Profile not found."),
    };
    let profile_for_md = profile.clone();
    let profile_for_calc = profile.clone();
    let computed = tokio::task::spawn_blocking(move || {
        let data = calculate_for_profile(&profile_for_calc, target_year)?;
        let markdown = if data
            .get("dob_only")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            dob_only::build_export_text(&profile_for_md, &data)
        } else {
            report::build_export_text(&profile_for_md, &data)
        };
        Ok::<String, String>(markdown)
    })
    .await;
    match computed {
        Ok(Ok(markdown)) => {
            let name = profile.get("name").and_then(|v| v.as_str()).unwrap_or("profile");
            let filename = safe_md_filename(name);
            let mut resp = markdown.into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/markdown; charset=utf-8"),
            );
            if let Ok(hv) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
                resp.headers_mut().insert(header::CONTENT_DISPOSITION, hv);
            }
            resp
        }
        Ok(Err(e)) => bad(StatusCode::INTERNAL_SERVER_ERROR, format!("Report generation failed: {}", e)),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Report generation failed."),
    }
}

async fn export_markdown(State(state): State<AppState>, body: Bytes) -> Response {
    let payload = parse_body(body);
    let ids: Vec<String> = match payload.get("ids").and_then(|v| v.as_array()) {
        Some(arr) if !arr.is_empty() => arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => return bad(StatusCode::BAD_REQUEST, "Provide a non-empty 'ids' list."),
    };
    let target_year = match payload.get("target_year").and_then(|v| v.as_i64()) {
        Some(v) => v as i32,
        None => 2026,
    };
    let folder_name = payload
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("calculated family files");
    let base = state.base.as_ref().clone();
    let folder_path = match resolve_inside_base(&base, folder_name) {
        Some(p) => p,
        None => return bad(StatusCode::BAD_REQUEST, "Folder must be inside the app directory."),
    };

    let profiles = {
        let _guard = state.lock.lock().unwrap();
        match load_profiles(&state) {
            Ok(p) => p,
            Err(_) => {
                return bad(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to read profiles database.",
                )
            }
        }
    };
    let mut by_id: HashMap<String, Value> = HashMap::new();
    for p in profiles {
        if let Some(id) = p.get("id").and_then(|v| v.as_str()) {
            by_id.insert(id.to_string(), p);
        }
    }
    let missing: Vec<String> = ids
        .iter()
        .filter(|id| !by_id.contains_key(*id))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return bad(
            StatusCode::NOT_FOUND,
            format!("Unknown profile ids: {:?}", missing),
        );
    }

    if let Err(e) = std::fs::create_dir_all(&folder_path) {
        return bad(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to create folder: {}", e));
    }

    let base_clone = base.clone();
    let folder_clone = folder_path.clone();
    let computed = tokio::task::spawn_blocking(move || -> Result<Vec<Value>, String> {
        let mut written = Vec::new();
        for pid in &ids {
            let profile = by_id.get(pid).cloned().unwrap_or_else(|| json!({}));
            let data = calculate_for_profile(&profile, target_year)?;
            let markdown = if data.get("dob_only").and_then(|v| v.as_bool()).unwrap_or(false) {
                dob_only::build_export_text(&profile, &data)
            } else {
                report::build_export_text(&profile, &data)
            };
            let name = profile.get("name").and_then(|v| v.as_str()).unwrap_or(pid);
            let filename = safe_md_filename(name);
            let out_path = folder_clone.join(&filename);
            std::fs::write(&out_path, markdown.as_bytes())
                .map_err(|e| format!("Failed to write {}: {}", out_path.display(), e))?;
            written.push(json!({
                "id": pid,
                "name": profile.get("name"),
                "file": filename,
                "path": out_path.to_string_lossy(),
                "bytes": markdown.len(),
            }));
        }
        let _ = base_clone;
        Ok(written)
    })
    .await;
    match computed {
        Ok(Ok(files)) => Json(json!({
            "success": true,
            "folder": folder_path.to_string_lossy(),
            "files": files,
        }))
        .into_response(),
        Ok(Err(e)) => bad(StatusCode::INTERNAL_SERVER_ERROR, format!("Report generation failed: {}", e)),
        Err(_) => bad(StatusCode::INTERNAL_SERVER_ERROR, "Report generation failed."),
    }
}

pub fn router(state: AppState) -> Router {
    let static_dir = state.base.join("static");
    Router::new()
        .route("/", get(index))
        .route("/profiles.json", get(profiles_raw))
        .route("/api/profiles", get(get_profiles).post(post_profile))
        .route("/api/profiles/:id", delete(delete_profile))
        .route("/api/calculate", post(calculate))
        .route("/api/calculate/default", get(calculate_default))
        .route("/api/calculate/dob-only", post(calculate_dob_only_api))
        .route("/api/profiles/:id/chart", get(profile_chart))
        .route("/api/profiles/:id/yogas", get(profile_yogas))
        .route("/api/profiles/:id/report.md", get(profile_report_md))
        .route("/api/export/markdown", post(export_markdown))
        .nest_service("/static", ServeDir::new(static_dir))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub fn run(base: PathBuf) {
    let state = AppState::new(base);
    let app = router(state);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    rt.block_on(async move {
        let addr = std::env::var("VORTEX2_BIND").unwrap_or_else(|_| "127.0.0.1:5000".to_string());
        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .unwrap_or_else(|e| panic!("failed to bind {}: {}", addr, e));
        println!("Vortex2 listening on http://{}", addr);
        axum::serve(listener, app).await.expect("server error");
    });
}

#[allow(dead_code)]
fn _ensure_path(_p: &Path) {}
