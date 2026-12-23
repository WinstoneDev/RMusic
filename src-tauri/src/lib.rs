pub mod api;
pub mod auth;
pub mod commands;
pub mod https;
pub mod navigation;
mod platform;
#[cfg(feature = "player-bench")]
pub mod player;
pub mod window;

#[cfg(target_os = "windows")]
const IDENTITY_BENCH_NAME: &str = "org.rmusic.identitybench";

#[cfg(target_os = "windows")]
pub fn has_identity_bench_package() -> bool {
    platform::current_package_matches(IDENTITY_BENCH_NAME, "CN=RMusic Identity Bench")
}

pub fn run() {
    let result = tauri::Builder::default()
        .manage(commands::StudioState::new())
        .invoke_handler(tauri::generate_handler![
            commands::connect,
            commands::disconnect,
            commands::search,
            commands::playlists,
            commands::tracks,
            commands::select,
            commands::close_player,
        ])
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
