pub mod api;
pub mod auth;
pub mod commands;
pub mod https;
pub mod navigation;
mod oauth;
mod platform;
pub mod player;
pub mod window;

#[cfg(target_os = "windows")]
const IDENTITY_BENCH_NAME: &str = "org.rmusic.identitybench";

#[cfg(target_os = "windows")]
pub fn has_identity_bench_package() -> bool {
    platform::current_package_matches(IDENTITY_BENCH_NAME, "CN=RMusic Identity Bench")
}

pub fn run() {
    use tauri::Manager;

    let result = tauri::Builder::default()
        .manage(commands::StudioState::new())
        .invoke_handler(tauri::generate_handler![
            commands::connect,
            commands::disconnect,
            commands::search,
            commands::playlists,
            commands::tracks,
            commands::select,
            commands::resize_player,
            commands::close_player,
        ])
        .setup(|app| {
            window::open_studio(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == commands::STUDIO_WINDOW_LABEL {
                match event {
                    tauri::WindowEvent::CloseRequested { .. } => {
                        player::close_studio_player(window.app_handle());
                    }
                    tauri::WindowEvent::Destroyed => {
                        player::close_studio_player(window.app_handle());
                        let _ = window.state::<commands::StudioState>().shutdown();
                    }
                    tauri::WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                        player::close_studio_player(window.app_handle());
                        let _ = window.state::<commands::StudioState>().close_player();
                    }
                    _ => {}
                }
            } else if window.label() == player::STUDIO_PLAYER_LABEL
                && matches!(
                    event,
                    tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                )
            {
                let _ = window.state::<commands::StudioState>().close_player();
            }
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|handle, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                player::close_studio_player(handle);
                let _ = handle.state::<commands::StudioState>().shutdown();
            }
        }),
        Err(_) => {
            eprintln!("Impossible de démarrer RMusic.");
            std::process::exit(1);
        }
    }
}
