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
    AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use url::Url;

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
