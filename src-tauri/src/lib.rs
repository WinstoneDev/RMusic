pub mod api;
pub mod artist_credits;
pub mod audio_engine;
pub mod auth;
pub mod commands;
pub mod https;
pub mod local_commands;
pub mod local_library;
pub mod lyrics;
pub mod metadata;
pub mod navigation;
mod oauth;
mod platform;
pub mod player;
pub mod provider;
pub mod window;
pub mod youtube_library;
pub mod youtube_ratings;
pub mod ytm;
pub mod ytm_session;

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
        .manage(local_commands::LocalAudioState::new())
        .manage(ytm_session::YtmSession::new())
        .manage(metadata::TheAudioDbClient::new())
        .invoke_handler(tauri::generate_handler![
            commands::connect,
            commands::disconnect,
            commands::search,
            commands::playlists,
            commands::tracks,
            commands::liked_videos,
            commands::subscriptions,
            commands::music_trends,
            commands::track_rating,
            commands::select,
            commands::resize_player,
            commands::close_player,
            commands::ytm_open_login,
            commands::ytm_hide_window,
            commands::ytm_status,
            commands::ytm_get_settings,
            commands::ytm_set_audio_quality,
            commands::metadata_artist,
            local_commands::provider_capabilities,
            local_commands::local_import_files,
            local_commands::local_import_folder,
            local_commands::local_library,
            local_commands::local_remove_track,
            local_commands::local_history,
            local_commands::local_lyrics,
            local_commands::player_state,
            local_commands::player_control,
            local_commands::player_load_local,
            local_commands::player_set_queue,
            local_commands::player_resume_state,
        ])
        .setup(|app| {
            let studio = window::open_studio(app.handle())?;
            let _ = studio.show();
            let _ = studio.set_focus();
            #[cfg(target_os = "windows")]
            if let Ok(hwnd) = studio.hwnd() {
                app.state::<local_commands::LocalAudioState>()
                    .attach_media_controls(hwnd.0 as isize);
            }
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(900));
                let handle = app_handle.clone();
                let _ = app_handle.run_on_main_thread(move || {
                    handle.state::<ytm_session::YtmSession>().prewarm(&handle);
                });
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == commands::STUDIO_WINDOW_LABEL {
                match event {
                    tauri::WindowEvent::CloseRequested { .. } => {
                        window
                            .state::<local_commands::LocalAudioState>()
                            .save_resume();
                        player::close_studio_player(window.app_handle());
                    }
                    tauri::WindowEvent::Destroyed => {
                        window.state::<local_commands::LocalAudioState>().shutdown();
                        window
                            .state::<ytm_session::YtmSession>()
                            .destroy(window.app_handle());
                        player::close_studio_player(window.app_handle());
                        let _ = window.state::<commands::StudioState>().shutdown();
                    }
                    tauri::WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                        // Background playback remains active for both local audio and the hidden YouTube Music session.
                        player::close_studio_player(window.app_handle());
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
                handle.state::<local_commands::LocalAudioState>().shutdown();
                handle.state::<ytm_session::YtmSession>().destroy(handle);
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
