//! Runtime controller for the hidden official `music.youtube.com` WebView (D15).
//!
//! The user signs in directly on Google's official page inside a dedicated
//! persistent WebView profile (`ytm-session-webview`). RMusic never reads
//! cookies or storage, and the remote page has no access to Tauri IPC.

use crate::{
    https::ThumbnailFetcher,
    provider::{
        PlaybackStateDto, PlaybackStatus, ProviderCapabilities, ProviderId, RepeatMode,
        UnifiedTrackDto,
    },
    ytm::{self, AudioQuality, YtmCommand, YtmSnapshot, YTM_HOME},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use url::Url;

pub const YTM_WINDOW_LABEL: &str = "ytm-player";
const PROFILE_DIR: &str = "ytm-session-webview";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmStatusDto {
    pub window_open: bool,
    pub login_visible: bool,
    pub ready: bool,
    pub has_api: bool,
    pub has_video: bool,
    pub raw_state: i64,
    pub host: String,
    pub signed_in: Option<bool>,
    pub ad: bool,
    pub track_title: String,
    pub track_artist: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmSettingsDto {
    pub audio_quality: AudioQuality,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PersistedSettings {
    audio_quality: AudioQuality,
}

#[derive(Default)]
struct CachedYtm {
    snapshot: Option<YtmSnapshot>,
    artwork_url: Option<String>,
    artwork_data_uri: Option<String>,
    artwork_loading: bool,
    login_visible: bool,
    auto_hide_after_login: bool,
    login_prompted_once: bool,
    last_video_id: Option<String>,
    was_playing_video_id: Option<String>,
    ended_seq: u64,
    ended_track_id: Option<String>,
    ended_cause: Option<&'static str>,
    pending_autoplay: bool,
    autoplay_attempts: u8,
    audio_quality: AudioQuality,
    settings_loaded: bool,
    quality_applied_for_video: Option<String>,
}

fn advance_ended_seq(
    was_playing: &mut Option<String>,
    last_video_id: Option<&str>,
    ended_seq: &mut u64,
    snap: &YtmSnapshot,
) -> Option<String> {
    if snap.ad {
        return None;
    }
    if snap.raw_state == 0 && was_playing.is_some() && *was_playing == snap.video_id {
        let ended = was_playing.take();
        *ended_seq = ended_seq.wrapping_add(1);
        return ended;
    }
    if let (Some(playing), Some(requested), Some(current)) = (
        was_playing.as_deref(),
        last_video_id,
        snap.video_id.as_deref(),
    ) {
        if playing == requested && current != requested {
            // YouTube Music auto-advanced past the requested track between polls.
            let ended = was_playing.take();
            *ended_seq = ended_seq.wrapping_add(1);
            return ended;
        }
    }
    if snap.status == PlaybackStatus::Playing && snap.video_id.is_some() {
        *was_playing = snap.video_id.clone();
        return None;
    }
    if snap.video_id.is_some() && *was_playing != snap.video_id {
        *was_playing = None;
    }
    None
}

#[derive(Clone)]
pub struct YtmSession {
    data: Arc<Mutex<CachedYtm>>,
    poll_in_flight: Arc<AtomicBool>,
    allow_close: Arc<AtomicBool>,
}

impl Default for YtmSession {
    fn default() -> Self {
        Self::new()
    }
}

impl YtmSession {
    pub fn new() -> Self {
        Self {
            data: Arc::new(Mutex::new(CachedYtm::default())),
            poll_in_flight: Arc::new(AtomicBool::new(false)),
            allow_close: Arc::new(AtomicBool::new(false)),
        }
    }

    fn ensure_window(
        &self,
        app: &AppHandle,
        show: bool,
        initial: Option<Url>,
    ) -> Result<(WebviewWindow, bool), &'static str> {
        if let Some(existing) = app.get_webview_window(YTM_WINDOW_LABEL) {
            if show {
                let _ = existing.show();
                let _ = existing.set_focus();
                if let Ok(mut data) = self.data.lock() {
                    data.login_visible = true;
                }
            }
            return Ok((existing, false));
        }

        let profile = app
            .path()
            .app_local_data_dir()
            .map_err(|_| "player")?
            .join(PROFILE_DIR);
        let initial_url: Url = match initial {
            Some(url) => url,
            None => YTM_HOME.parse().map_err(|_| "player")?,
        };
        let window =
            WebviewWindowBuilder::new(app, YTM_WINDOW_LABEL, WebviewUrl::External(initial_url))
                .title("RMusic — Connexion YouTube Music")
                .inner_size(1024.0, 720.0)
                .min_inner_size(480.0, 360.0)
                .background_color(tauri::window::Color(0x0c, 0x0b, 0x0f, 0xff))
                .visible(show)
                .data_directory(profile)
                .additional_browser_args(
                    "--disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --autoplay-policy=no-user-gesture-required",
                )
                .initialization_script(ytm::NO_BEFOREUNLOAD_SCRIPT)
                .disable_drag_drop_handler()
                .devtools(false)
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .on_navigation(ytm::is_allowed_navigation)
                .on_permission_request(|_, kind| {
                    use tauri::webview::{PermissionKind, PermissionResponse};
                    match kind {
                        PermissionKind::MediaKeySystemAccess | PermissionKind::Autoplay => {
                            PermissionResponse::Allow
                        }
                        _ => PermissionResponse::Deny,
                    }
                })
                .build()
                .map_err(|_| "player")?;

        let data = self.data.clone();
        let allow_close = self.allow_close.clone();
        let window_clone = window.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if !allow_close.load(Ordering::Acquire) {
                    // Keep the session and playback alive in the background.
                    api.prevent_close();
                    let _ = window_clone.hide();
                    if let Ok(mut guard) = data.lock() {
                        guard.login_visible = false;
                        guard.auto_hide_after_login = false;
                    }
                }
            } else if matches!(event, WindowEvent::Destroyed) {
                if let Ok(mut guard) = data.lock() {
                    guard.login_visible = false;
                    guard.auto_hide_after_login = false;
                    guard.snapshot = None;
                }
            }
        });

        if let Ok(mut guard) = self.data.lock() {
            guard.login_visible = show;
        }
        Ok((window, true))
    }

    fn settings_path(app: &AppHandle) -> Option<PathBuf> {
        app.path()
            .app_local_data_dir()
            .ok()
            .map(|dir| dir.join("settings.json"))
    }

    fn ensure_settings_loaded(&self, app: &AppHandle) {
        let already = self.data.lock().map(|g| g.settings_loaded).unwrap_or(true);
        if already {
            return;
        }
        let loaded = Self::settings_path(app)
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<PersistedSettings>(&s).ok())
            .unwrap_or_default();
        if let Ok(mut guard) = self.data.lock() {
            guard.audio_quality = loaded.audio_quality;
            guard.settings_loaded = true;
        }
    }

    pub fn get_settings(&self, app: &AppHandle) -> YtmSettingsDto {
        self.ensure_settings_loaded(app);
        let audio_quality = self
            .data
            .lock()
            .map(|g| g.audio_quality)
            .unwrap_or(AudioQuality::Auto);
        YtmSettingsDto { audio_quality }
    }

    pub fn set_audio_quality(&self, app: &AppHandle, quality: AudioQuality) -> YtmSettingsDto {
        self.ensure_settings_loaded(app);
        if let Ok(mut guard) = self.data.lock() {
            guard.audio_quality = quality;
            guard.quality_applied_for_video = None;
        }
        if let Some(path) = Self::settings_path(app) {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let tmp = path.with_extension("json.tmp");
            if let Ok(json) = serde_json::to_string_pretty(&PersistedSettings {
                audio_quality: quality,
            }) {
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::rename(&tmp, &path);
                }
            }
        }
        if let Some(window) = app.get_webview_window(YTM_WINDOW_LABEL) {
            let _ = window.eval(quality.quality_script());
        }
        YtmSettingsDto {
            audio_quality: quality,
        }
    }

    pub fn prewarm(&self, app: &AppHandle) {
        self.ensure_settings_loaded(app);
        let _ = self.ensure_window(app, false, None);
    }

    pub fn open_login(&self, app: &AppHandle) -> Result<(), &'static str> {
        let _ = self.ensure_window(app, true, None)?;
        if let Ok(mut guard) = self.data.lock() {
            guard.auto_hide_after_login = true;
            guard.login_prompted_once = true;
        }
        self.trigger_poll(app);
        Ok(())
    }

    pub fn hide_window(&self, app: &AppHandle) {
        if let Some(window) = app.get_webview_window(YTM_WINDOW_LABEL) {
            let _ = window.hide();
        }
        if let Ok(mut guard) = self.data.lock() {
            guard.login_visible = false;
            guard.auto_hide_after_login = false;
        }
    }

    pub fn open_track(&self, app: &AppHandle, destination: &Url) -> Result<(), &'static str> {
        self.ensure_settings_loaded(app);
        let video_id = destination
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.into_owned())
            .or_else(|| {
                destination
                    .path_segments()
                    .and_then(|mut s| (s.next() == Some("embed")).then(|| s.next()).flatten())
                    .map(str::to_owned)
            })
            .ok_or("invalid")?;
        let target = ytm::watch_url(&video_id, None).ok_or("invalid")?;
        let should_prompt_login = self
            .data
            .lock()
            .ok()
            .map(|g| {
                g.snapshot.as_ref().and_then(|s| s.signed_in) == Some(false)
                    && !g.login_prompted_once
            })
            .unwrap_or(false);
        let (window, created) =
            self.ensure_window(app, should_prompt_login, Some(target.clone()))?;
        if should_prompt_login {
            let _ = window.show();
            let _ = window.set_focus();
        } else {
            let _ = window.hide();
        }
        let can_soft_load = !created
            && self
                .data
                .lock()
                .ok()
                .and_then(|g| g.snapshot.as_ref().map(|s| s.has_api))
                .unwrap_or(false);
        if let Ok(mut guard) = self.data.lock() {
            guard.login_visible = should_prompt_login;
            if should_prompt_login {
                guard.auto_hide_after_login = true;
                guard.login_prompted_once = true;
            }
            guard.last_video_id = Some(video_id.clone());
            guard.was_playing_video_id = None;
            if !can_soft_load {
                guard.snapshot = None;
            }
            guard.artwork_url = None;
            guard.artwork_data_uri = None;
            guard.quality_applied_for_video = None;
            guard.pending_autoplay = true;
            guard.autoplay_attempts = 0;
        }
        if !created {
            if can_soft_load {
                if let Some(script) = ytm::load_video_script(&video_id) {
                    let _ = window.eval(ytm::NO_BEFOREUNLOAD_SCRIPT);
                    let _ = window.eval(script);
                } else {
                    let _ = window.eval(ytm::NO_BEFOREUNLOAD_SCRIPT);
                    window.navigate(target).map_err(|_| "player")?;
                }
            } else {
                let _ = window.eval(ytm::NO_BEFOREUNLOAD_SCRIPT);
                window.navigate(target).map_err(|_| "player")?;
            }
        }
        self.trigger_poll(app);
        Ok(())
    }

    pub fn send_command(&self, app: &AppHandle, action: &str, value: Option<f64>) -> bool {
        let Some(cmd) = YtmCommand::parse(action, value) else {
            return false;
        };
        if matches!(cmd, YtmCommand::Pause) {
            if let Ok(mut guard) = self.data.lock() {
                guard.pending_autoplay = false;
            }
        }
        let Some(window) = app.get_webview_window(YTM_WINDOW_LABEL) else {
            return false;
        };
        let ok = window.eval(cmd.script()).is_ok();
        if ok {
            self.trigger_poll(app);
        }
        ok
    }

    pub fn pause_if_open(&self, app: &AppHandle) {
        if app.get_webview_window(YTM_WINDOW_LABEL).is_some() {
            let _ = self.send_command(app, "pause", None);
        }
    }

    pub fn trigger_poll(&self, app: &AppHandle) {
        let Some(window) = app.get_webview_window(YTM_WINDOW_LABEL) else {
            return;
        };
        if self.poll_in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        let data = self.data.clone();
        let in_flight = self.poll_in_flight.clone();
        let app_handle = app.clone();
        let res = window.eval_with_callback(ytm::READ_SCRIPT, move |json| {
            in_flight.store(false, Ordering::Release);
            let Some(snap) = ytm::parse_snapshot(&json) else {
                return;
            };
            let (fetch_url, should_autoplay, apply_quality, auto_hide_video) = {
                let Ok(mut guard) = data.lock() else {
                    return;
                };
                let candidate = snap
                    .artwork_url
                    .clone()
                    .or_else(|| snap.video_id.as_deref().and_then(ytm::fallback_artwork));
                let need_fetch = match (&candidate, &guard.artwork_url) {
                    (Some(next), Some(prev)) => next != prev && !guard.artwork_loading,
                    (Some(_), None) => !guard.artwork_loading,
                    _ => false,
                };
                if need_fetch {
                    guard.artwork_url = candidate.clone();
                    guard.artwork_data_uri = None;
                    guard.artwork_loading = true;
                }
                let auto_hide_video = if guard.login_visible
                    && guard.auto_hide_after_login
                    && snap.signed_in == Some(true)
                    && snap.host == "music.youtube.com"
                {
                    guard.login_visible = false;
                    guard.auto_hide_after_login = false;
                    guard.pending_autoplay = guard.last_video_id.is_some();
                    guard.autoplay_attempts = 0;
                    Some(guard.last_video_id.clone())
                } else {
                    None
                };
                let mut autoplay = false;
                if snap.status == PlaybackStatus::Playing {
                    guard.pending_autoplay = false;
                } else if guard.pending_autoplay && snap.ready && guard.autoplay_attempts < 12 {
                    guard.autoplay_attempts += 1;
                    autoplay = true;
                }
                let apply_quality = if snap.has_api
                    && guard.audio_quality != AudioQuality::Auto
                    && snap.video_id.is_some()
                    && guard.quality_applied_for_video != snap.video_id
                {
                    guard.quality_applied_for_video = snap.video_id.clone();
                    Some(guard.audio_quality)
                } else {
                    None
                };
                let mut was_playing = guard.was_playing_video_id.take();
                let mut ended_seq = guard.ended_seq;
                let ended_video = advance_ended_seq(
                    &mut was_playing,
                    guard.last_video_id.as_deref(),
                    &mut ended_seq,
                    &snap,
                );
                guard.was_playing_video_id = was_playing;
                guard.ended_seq = ended_seq;
                if let Some(vid) = ended_video {
                    guard.ended_track_id = Some(crate::api::stable_track_id(&vid));
                    guard.ended_cause = Some("natural");
                }
                guard.snapshot = Some(snap);
                (
                    if need_fetch { candidate } else { None },
                    autoplay,
                    apply_quality,
                    auto_hide_video,
                )
            };
            if let Some(resume_id) = auto_hide_video {
                if let Some(win) = app_handle.get_webview_window(YTM_WINDOW_LABEL) {
                    let _ = win.hide();
                    if let Some(video_id) = resume_id {
                        if let Some(script) = ytm::load_video_script(&video_id) {
                            let _ = win.eval(ytm::NO_BEFOREUNLOAD_SCRIPT);
                            let _ = win.eval(script);
                        } else if let Some(target) = ytm::watch_url(&video_id, None) {
                            let _ = win.eval(ytm::NO_BEFOREUNLOAD_SCRIPT);
                            let _ = win.navigate(target);
                        }
                    }
                }
            }
            if let Some(quality) = apply_quality {
                if let Some(win) = app_handle.get_webview_window(YTM_WINDOW_LABEL) {
                    let _ = win.eval(quality.quality_script());
                }
            }
            if should_autoplay {
                if let Some(win) = app_handle.get_webview_window(YTM_WINDOW_LABEL) {
                    let _ = win.eval(YtmCommand::Play.script());
                }
            }
            if let Some(url) = fetch_url {
                let data_bg = data.clone();
                std::thread::spawn(move || {
                    let fetched = ThumbnailFetcher::new().and_then(|f| f.fetch_data_url(&url));
                    if let Ok(mut guard) = data_bg.lock() {
                        if guard.artwork_url.as_deref() == Some(url.as_str()) {
                            guard.artwork_data_uri = fetched;
                        }
                        guard.artwork_loading = false;
                    }
                });
            }
        });
        if res.is_err() {
            self.poll_in_flight.store(false, Ordering::Release);
        }
    }

    pub fn status(&self, app: &AppHandle) -> YtmStatusDto {
        self.trigger_poll(app);
        let win = app.get_webview_window(YTM_WINDOW_LABEL);
        let window_open = win.is_some();
        let url_host = win
            .and_then(|w| w.url().ok())
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let Ok(guard) = self.data.lock() else {
            return YtmStatusDto {
                window_open,
                login_visible: false,
                ready: false,
                has_api: false,
                has_video: false,
                raw_state: -99,
                host: url_host,
                signed_in: None,
                ad: false,
                track_title: String::new(),
                track_artist: String::new(),
            };
        };
        let snap = guard.snapshot.as_ref();
        let host = snap
            .map(|s| s.host.clone())
            .filter(|h| !h.is_empty())
            .unwrap_or(url_host);
        YtmStatusDto {
            window_open,
            login_visible: guard.login_visible,
            ready: snap.is_some_and(|s| s.ready),
            has_api: snap.is_some_and(|s| s.has_api),
            has_video: snap.is_some_and(|s| s.has_video),
            raw_state: snap.map(|s| s.raw_state).unwrap_or(-99),
            host,
            signed_in: snap.and_then(|s| s.signed_in),
            ad: snap.is_some_and(|s| s.ad),
            track_title: snap.map(|s| s.title.clone()).unwrap_or_default(),
            track_artist: snap.map(|s| s.artist.clone()).unwrap_or_default(),
        }
    }

    pub fn playback_snapshot(&self, app: &AppHandle) -> Option<PlaybackStateDto> {
        self.trigger_poll(app);
        let guard = self.data.lock().ok()?;
        let snap = guard.snapshot.as_ref()?;
        let video_id = snap
            .video_id
            .clone()
            .or_else(|| guard.last_video_id.clone())?;
        let title = snap.title.clone();
        let track = UnifiedTrackDto {
            track_ref: format!("ytm_{video_id}"),
            track_id: Some(crate::api::stable_track_id(&video_id)),
            provider: ProviderId::YoutubeMusic,
            title,
            artist: snap.artist.clone(),
            album: snap.album.clone(),
            duration_ms: snap.duration_ms,
            thumbnail: guard.artwork_data_uri.clone(),
            availability: "candidate".to_owned(),
            has_lyrics: false,
            format: Some("YouTube Music".to_owned()),
        };
        Some(PlaybackStateDto {
            status: snap.status,
            active_provider: Some(ProviderId::YoutubeMusic),
            current_track: Some(track),
            position_ms: snap.position_ms,
            duration_ms: snap.duration_ms,
            volume: snap.volume,
            muted: snap.muted,
            shuffle: false,
            repeat: RepeatMode::Off,
            queue_index: None,
            queue_len: 0,
            ended_seq: guard.ended_seq,
            ended_track_id: guard.ended_track_id.clone(),
            ended_cause: guard.ended_cause.map(str::to_owned),
            error_code: None,
            capabilities: ProviderCapabilities::YOUTUBE_MUSIC,
        })
    }

    pub fn destroy(&self, app: &AppHandle) {
        self.allow_close.store(true, Ordering::Release);
        if let Some(window) = app.get_webview_window(YTM_WINDOW_LABEL) {
            let _ = window.destroy();
        }
        if let Ok(mut guard) = self.data.lock() {
            guard.login_visible = false;
            guard.snapshot = None;
            guard.was_playing_video_id = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(
        video_id: Option<&str>,
        status: PlaybackStatus,
        raw_state: i64,
        ad: bool,
    ) -> YtmSnapshot {
        YtmSnapshot {
            ready: true,
            has_api: true,
            has_video: true,
            raw_state,
            signed_in: Some(true),
            host: "music.youtube.com".to_owned(),
            video_id: video_id.map(str::to_owned),
            title: "Titre".to_owned(),
            artist: "Artiste".to_owned(),
            album: String::new(),
            artwork_url: None,
            status,
            position_ms: 0,
            duration_ms: 180_000,
            volume: 1.0,
            muted: false,
            ad,
        }
    }

    #[test]
    fn ended_seq_increments_once_on_natural_end() {
        let mut was_playing = None;
        let mut seq = 0;
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("abc"),
                &mut seq,
                &snap(Some("abc"), PlaybackStatus::Playing, 1, false)
            ),
            None
        );
        assert_eq!(seq, 0);
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("abc"),
                &mut seq,
                &snap(Some("abc"), PlaybackStatus::Stopped, 0, false)
            ),
            Some("abc".to_owned())
        );
        assert_eq!(seq, 1);
        // Repeated ended poll must NOT double-increment.
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("abc"),
                &mut seq,
                &snap(Some("abc"), PlaybackStatus::Stopped, 0, false)
            ),
            None
        );
        assert_eq!(seq, 1);
    }

    #[test]
    fn ended_seq_detects_direct_autoplay_transition_past_requested_track() {
        let mut was_playing = None;
        let mut seq = 0;
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("vidA"),
                &mut seq,
                &snap(Some("vidA"), PlaybackStatus::Playing, 1, false)
            ),
            None
        );
        assert_eq!(seq, 0);
        // YouTube Music skipped straight to vidB between polls without exposing state 0.
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("vidA"),
                &mut seq,
                &snap(Some("vidB"), PlaybackStatus::Playing, 1, false)
            ),
            Some("vidA".to_owned())
        );
        assert_eq!(seq, 1);
        // Subsequent polls on vidB must NOT double-increment while RMusic loads its queue track.
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("vidA"),
                &mut seq,
                &snap(Some("vidB"), PlaybackStatus::Playing, 1, false)
            ),
            None
        );
        assert_eq!(seq, 1);
    }

    #[test]
    fn ended_seq_ignores_ads_and_never_started_tracks() {
        let mut was_playing = None;
        let mut seq = 0;
        // Stop/end without ever playing.
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("abc"),
                &mut seq,
                &snap(Some("abc"), PlaybackStatus::Stopped, 0, false)
            ),
            None
        );
        assert_eq!(seq, 0);
        // Ad playing then ad ending must NOT advance the user's queue.
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("abc"),
                &mut seq,
                &snap(Some("abc"), PlaybackStatus::Playing, 1, true)
            ),
            None
        );
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                Some("abc"),
                &mut seq,
                &snap(Some("abc"), PlaybackStatus::Stopped, 0, true)
            ),
            None
        );
        assert_eq!(seq, 0);
    }

    #[test]
    fn ended_seq_ignores_different_video_end() {
        let mut was_playing = None;
        let mut seq = 0;
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                None,
                &mut seq,
                &snap(Some("vid1"), PlaybackStatus::Playing, 1, false)
            ),
            None
        );
        assert_eq!(
            advance_ended_seq(
                &mut was_playing,
                None,
                &mut seq,
                &snap(Some("vid2"), PlaybackStatus::Stopped, 0, false)
            ),
            None
        );
        assert_eq!(seq, 0);
    }
}
