pub mod navigation;
mod platform;
pub mod window;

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
