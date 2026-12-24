#[cfg(target_os = "windows")]
mod windows;

#[cfg(windows)]
pub(crate) use windows::player::{
    dock_player_window, install_player_for_host, reposition_player_window,
};

#[cfg(all(windows, feature = "player-bench"))]
pub(crate) use windows::player::install_player;

#[cfg(target_os = "windows")]
pub use windows::{install, ACCOUNT_SUPPORTED};

#[cfg(target_os = "windows")]
pub(crate) use windows::{current_package_matches, current_package_name};

#[cfg(not(target_os = "windows"))]
pub(crate) fn current_package_name() -> Option<String> {
    None
}

#[cfg(target_os = "windows")]
pub(crate) use windows::media_controls::{MediaAction, WindowsMediaControls};

#[cfg(not(target_os = "windows"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaAction {
    Play,
    Pause,
    Next,
    Previous,
}

#[cfg(not(target_os = "windows"))]
pub(crate) struct WindowsMediaControls;

#[cfg(not(target_os = "windows"))]
impl WindowsMediaControls {
    pub(crate) fn attach(
        _hwnd_raw: isize,
        _on_action: std::sync::Arc<dyn Fn(MediaAction) + Send + Sync + 'static>,
    ) -> Option<Self> {
        None
    }

    pub(crate) fn update_metadata(&self, _title: &str, _artist: &str, _album: &str) {}

    pub(crate) fn update_status(&self, _status: crate::provider::PlaybackStatus) {}
}

#[cfg(target_os = "windows")]
pub(crate) use windows::cred_store::{
    delete_refresh_token, load_refresh_token, save_refresh_token,
};

#[cfg(not(target_os = "windows"))]
pub(crate) fn save_refresh_token(_token: &str) -> Result<(), ()> {
    Err(())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn load_refresh_token() -> Option<String> {
    None
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn delete_refresh_token() -> Result<(), ()> {
    Ok(())
}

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
