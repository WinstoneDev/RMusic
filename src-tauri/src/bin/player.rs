#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            rmusic::player::open_bench(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Le banc de lecture nécessite Windows.");
    std::process::exit(1);
}
