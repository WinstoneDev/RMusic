#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
fn main() -> tauri::Result<()> {
    use tauri::Manager;

    let title = if rmusic::has_identity_bench_package() {
        "RMusic T04a — Identité conforme"
    } else {
        "RMusic T04a — Identité refusée"
    };
    tauri::Builder::default()
        .setup(move |app| {
            let profile = app
                .path()
                .app_local_data_dir()?
                .join("identity-bench-webview");
            tauri::WebviewWindowBuilder::new(
                app,
                "identity",
                tauri::WebviewUrl::External("about:blank".parse().expect("fixed URL")),
            )
            .title(title)
            .data_directory(profile)
            .incognito(true)
            .on_navigation(|url| url.as_str() == "about:blank")
            .disable_javascript()
            .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("Le banc d’identité nécessite Windows.");
    std::process::exit(1);
}
