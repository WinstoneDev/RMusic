#[cfg(target_os = "windows")]
mod windows;

#[cfg(all(windows, feature = "player-bench"))]
pub(crate) use windows::player::install_player;

#[cfg(target_os = "windows")]
pub use windows::{install, ACCOUNT_SUPPORTED};

#[cfg(target_os = "windows")]
pub(crate) use windows::current_package_matches;

#[cfg(target_os = "windows")]
pub(crate) use windows::open_system_browser;

#[cfg(not(target_os = "windows"))]
pub(crate) fn open_system_browser(_url: &url::Url) -> Result<(), crate::auth::AuthError> {
    Err(crate::auth::AuthError::Io)
}

#[cfg(not(target_os = "windows"))]
pub const ACCOUNT_SUPPORTED: bool = false;

#[cfg(not(target_os = "windows"))]
pub fn install(
    window: &tauri::WebviewWindow,
    _policy: crate::navigation::Policy,
    ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    destination: url::Url,
) -> tauri::Result<()> {
    ready.store(true, std::sync::atomic::Ordering::Release);
    window.navigate(destination)
}
