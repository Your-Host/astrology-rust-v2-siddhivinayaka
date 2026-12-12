use chrono::NaiveDate;
use vortex2::engine::compute_chart;

fn main() {
    vortex2::engine::core::init();
    let dt = NaiveDate::from_ymd_opt(2008, 4, 13)
        .unwrap()
        .and_hms_opt(6, 35, 0)
        .unwrap();
    let start = std::time::Instant::now();
    let v = compute_chart(dt, 22.5726, 88.3639, 2026, 5.5).unwrap();
    let elapsed = start.elapsed();
    std::fs::write("chart_rust.json", serde_json::to_string_pretty(&v).unwrap()).unwrap();
    eprintln!("computed in {:?}", elapsed);
    println!("{}", serde_json::to_string_pretty(&v["birth_details"]).unwrap());
}
