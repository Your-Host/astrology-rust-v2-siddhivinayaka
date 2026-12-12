use vortex2::engine::core;
use vortex2::server;

fn main() {
    let base = server::base_dir();
    core::init_from_dir(&base);
    println!("Vortex2 - Vedic Astrology Suite (Rust/axum)");
    println!("Base directory: {}", base.display());
    server::run(base);
}
