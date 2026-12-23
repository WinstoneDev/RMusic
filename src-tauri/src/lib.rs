pub mod navigation;
mod platform;
pub mod window;

#[cfg(target_os = "windows")]
pub fn has_identity_bench_package() -> bool {
    platform::current_package_matches("org.rmusic.identitybench", "CN=RMusic Identity Bench")
}

pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            window::open(app.handle(), None, None)?;
            Ok(())
        })
        .run(tauri::generate_context!());
    if result.is_err() {
        eprintln!("Impossible de démarrer RMusic.");
        std::process::exit(1);
    }
}
