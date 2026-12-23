use crate::{
    navigation::{Policy, HOME, NEUTRAL_TITLE},
    platform,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
};
use tauri::{
    webview::{NewWindowResponse, PermissionKind, PermissionResponse},
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use url::Url;

/// Exact local URLs allowed inside the privileged `studio` window.
pub fn is_allowed_studio_url(url: &Url) -> bool {
    matches!(
        url.as_str(),
        "http://tauri.localhost/"
            | "http://tauri.localhost/studio.html"
            | "tauri://localhost/"
            | "tauri://localhost/studio.html"
    )
}

pub fn open_studio(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let profile = app.path().app_local_data_dir()?.join("studio-webview");
    WebviewWindowBuilder::new(
        app,
        crate::commands::STUDIO_WINDOW_LABEL,
        WebviewUrl::App("studio.html".into()),
    )
    .title("RMusic — Studio")
    .inner_size(1280.0, 800.0)
    .min_inner_size(800.0, 600.0)
    .fullscreen(false)
    .disable_drag_drop_handler()
    .devtools(false)
    .incognito(true)
    .data_directory(profile)
    .on_navigation(is_allowed_studio_url)
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .on_download(|_, _| false)
    .on_permission_request(|_, _| PermissionResponse::Deny)
    .build()
}

/// Counts requests made by the isolated fixture, without inspecting their URLs.
pub struct TestRequests {
    pub popups: AtomicUsize,
    pub downloads: AtomicUsize,
    pub download_path: PathBuf,
}

pub fn open(
    app: &AppHandle,
    test: Option<(Policy, Url, Arc<TestRequests>)>,
    data_directory: Option<PathBuf>,
) -> tauri::Result<WebviewWindow> {
    let (policy, destination, requests) = match test {
        Some((policy, destination, requests)) => (policy, destination, Some(requests)),
        None => (
            Policy::production(platform::ACCOUNT_SUPPORTED),
            Url::parse(HOME).expect("fixed home URL"),
            None,
        ),
    };
    let ready = Arc::new(AtomicBool::new(false));
    let filter_ready = ready.clone();
    let filter = policy.clone();
    let popup_requests = requests.clone();
    let mut builder = WebviewWindowBuilder::new(
        app,
        "player",
        WebviewUrl::External(Url::parse("about:blank").expect("fixed bootstrap URL")),
    )
    .title(NEUTRAL_TITLE)
    .inner_size(1100.0, 750.0)
    .fullscreen(false)
    .disable_drag_drop_handler()
    .devtools(false)
    .on_navigation(move |url| {
        if filter_ready.load(Ordering::Acquire) {
            filter.allows(url)
        } else {
            url.as_str() == "about:blank"
        }
    })
    .on_new_window(move |_, _| {
        if let Some(requests) = &popup_requests {
            requests.popups.fetch_add(1, Ordering::Relaxed);
        }
        NewWindowResponse::Deny
    })
    .on_download(move |_, event| {
        if let tauri::webview::DownloadEvent::Requested { destination, .. } = event {
            if let Some(requests) = &requests {
                *destination = requests.download_path.clone();
                requests.downloads.fetch_add(1, Ordering::Relaxed);
            }
        }
        false
    })
    .on_permission_request(|_, kind| match kind {
        PermissionKind::Autoplay | PermissionKind::MediaKeySystemAccess => {
            PermissionResponse::Default
        }
        _ => PermissionResponse::Deny,
    });
    if let Some(directory) = data_directory {
        builder = builder.data_directory(directory);
    }
    let window = builder.build()?;
    platform::install(&window, policy, ready, destination)?;
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_url_allowlist_is_exact() {
        for allowed in [
            "http://tauri.localhost/",
            "http://tauri.localhost/studio.html",
            "tauri://localhost/",
            "tauri://localhost/studio.html",
        ] {
            assert!(is_allowed_studio_url(&Url::parse(allowed).unwrap()));
        }
        for rejected in [
            "http://tauri.localhost/index.html",
            "http://tauri.localhost/studio.html?x=1",
            "http://tauri.localhost/studio.html#hash",
            "http://tauri.localhost:8080/studio.html",
            "https://music.youtube.com/",
            "about:blank",
        ] {
            assert!(!is_allowed_studio_url(&Url::parse(rejected).unwrap()));
        }
    }
}
