//! Pure logic of the YouTube Music session bridge (D15).
//!
//! RMusic drives the official `music.youtube.com` web client, loaded in a
//! dedicated hidden WebView with the user's own session. This module holds the
//! testable parts: navigation allowlist, URL builders, the fixed scripts sent
//! to the page and the strict parsing of the untrusted page snapshot.
//!
//! Invariants:
//! - No script reads `document.cookie`, storage or tokens. Only the official
//!   player API (`#movie_player`), `navigator.mediaSession` and the boolean
//!   `LOGGED_IN` flag are read.
//! - Every script is a fixed template; numeric arguments are validated and
//!   formatted by Rust. No string coming from the UI or the page is injected.
//! - The page snapshot is untrusted: bounded size, typed parsing, truncated
//!   strings, validated identifiers and artwork host.

use crate::provider::PlaybackStatus;
use serde::{Deserialize, Serialize};
use url::Url;

/// Preferred playback quality sent to the hidden `music.youtube.com` player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioQuality {
    #[default]
    Auto,
    Low,
    Normal,
    High,
    Max,
}

impl AudioQuality {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "auto" => Some(Self::Auto),
            "low" => Some(Self::Low),
            "normal" => Some(Self::Normal),
            "high" => Some(Self::High),
            "max" => Some(Self::Max),
            _ => None,
        }
    }

    pub fn quality_script(self) -> String {
        let level = match self {
            Self::Auto => return "(() => true)()".to_owned(),
            Self::Low => "tiny",
            Self::Normal => "medium",
            Self::High => "large",
            Self::Max => "hd720",
        };
        format!(
            "(() => {{ try {{ const p = document.getElementById('movie_player'); \
             if (!p) {{ return false; }} \
             if (typeof p.setPlaybackQualityRange === 'function') {{ p.setPlaybackQualityRange('{level}', '{level}'); }} \
             if (typeof p.setPlaybackQuality === 'function') {{ p.setPlaybackQuality('{level}'); }} \
             return true; }} catch (_e) {{ return false; }} }})()"
        )
    }
}

pub const YTM_HOME: &str = "https://music.youtube.com/";
const MAX_SNAPSHOT_BYTES: usize = 32 * 1024;
const MAX_TEXT_CHARS: usize = 300;
const MAX_SEEK_MS: f64 = 86_400_000.0;

/// Fixed initialization script that suppresses YouTube Music's `beforeunload`
/// confirmation dialog when switching tracks. Never touches cookies or storage.
pub const NO_BEFOREUNLOAD_SCRIPT: &str = r#"(() => {
  try {
    const block = (e) => { e.stopImmediatePropagation(); };
    window.addEventListener('beforeunload', block, true);
    Object.defineProperty(window, 'onbeforeunload', {
      configurable: true,
      get: () => null,
      set: () => {},
    });
  } catch (_e) {}
})()"#;

/// Builds a fixed script that loads a validated YouTube video ID directly in
/// the existing player without reloading the page.
pub fn load_video_script(video_id: &str) -> Option<String> {
    if !valid_video_id(video_id) {
        return None;
    }
    Some(format!(
        "(() => {{ try {{ const p = document.getElementById('movie_player'); \
         if (!p || typeof p.loadVideoById !== 'function') {{ return false; }} \
         p.loadVideoById('{video_id}'); return true; }} catch (_e) {{ return false; }} }})()"
    ))
}

/// Script evaluated periodically in the page. It returns a plain object
/// (serialized to JSON by WebView2). It never touches cookies or storage.
pub const READ_SCRIPT: &str = r#"(() => {
  try {
    const p = document.getElementById('movie_player');
    const v = document.querySelector('video');
    const md = navigator.mediaSession ? navigator.mediaSession.metadata : null;
    const barTitle = document.querySelector('ytmusic-player-bar .title');
    const barByline = document.querySelector('ytmusic-player-bar .byline');
    let art = '';
    if (md && md.artwork && md.artwork.length) {
      let best = -1;
      for (const a of md.artwork) {
        const w = parseInt(String(a.sizes || '0').split('x')[0], 10) || 0;
        if (w > best && w <= 600) { best = w; art = String(a.src || ''); }
      }
      if (!art) { art = String(md.artwork[0].src || ''); }
    }
    if (!art) {
      const barImg = document.querySelector('ytmusic-player-bar img.image');
      if (barImg && barImg.src) { art = String(barImg.src); }
    }
    const api = !!(p && typeof p.playVideo === 'function');
    const d = api && typeof p.getVideoData === 'function' ? (p.getVideoData() || {}) : {};
    const cfg = window.ytcfg && typeof window.ytcfg.get === 'function' ? window.ytcfg.get('LOGGED_IN') : null;
    const hasSignInLink = !!document.querySelector('ytmusic-nav-bar a.sign-in-link, ytmusic-nav-bar a[href*="ServiceLogin"]');
    const hasAvatarBtn = !!document.querySelector('ytmusic-nav-bar #avatar-btn, ytmusic-nav-bar ytmusic-settings-button#button img');
    const signedIn = typeof cfg === 'boolean' ? cfg : (hasSignInLink ? false : (hasAvatarBtn ? true : null));
    const playerState = api && typeof p.getPlayerState === 'function' ? Number(p.getPlayerState()) : -2;
    const videoState = v ? (v.ended ? 0 : v.paused ? 2 : 1) : -2;
    const effectiveState = (v && v.ended)
      ? 0
      : (playerState === 1 || playerState === 2 || playerState === 3 || playerState === 0
        ? playerState
        : videoState);
    const apiDur = api && typeof p.getDuration === 'function' ? Number(p.getDuration()) || 0 : 0;
    const vidDur = v && isFinite(v.duration) && v.duration > 0 ? Number(v.duration) : 0;
    const apiVol = api && typeof p.getVolume === 'function' ? Number(p.getVolume()) : NaN;
    const vol = isFinite(apiVol) ? apiVol : (v && isFinite(v.volume) ? v.volume * 100 : 100);
    const muted = api && typeof p.isMuted === 'function' ? p.isMuted() === true : (v ? v.muted === true : false);
    const rawArtist = (md && md.artist) || d.author || (barByline ? (barByline.textContent || '').split('•')[0] : '');
    return {
      ready: api || !!v,
      hasApi: api,
      hasVideo: !!v,
      signedIn: signedIn,
      host: String(location.hostname || ''),
      videoId: String(d.video_id || ''),
      title: String((md && md.title) || d.title || (barTitle ? barTitle.textContent : '') || ''),
      artist: String(rawArtist || ''),
      album: String((md && md.album) || ''),
      artwork: art,
      state: effectiveState,
      position: v && isFinite(v.currentTime) ? Number(v.currentTime) : 0,
      duration: apiDur > 0 ? apiDur : vidDur,
      volume: vol,
      muted: muted,
      ad: !!document.querySelector('#movie_player.ad-showing')
    };
  } catch (_e) {
    return { ready: false };
  }
})()"#;

/// Commands accepted by the bridge. Values are validated before formatting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum YtmCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    SeekMs(f64),
    Volume(f64),
    Mute(Option<bool>),
}

impl YtmCommand {
    pub fn parse(action: &str, value: Option<f64>) -> Option<Self> {
        let finite = value.filter(|v| v.is_finite());
        Some(match action {
            "play" => Self::Play,
            "pause" => Self::Pause,
            "toggle" => Self::Toggle,
            "next" => Self::Next,
            "previous" => Self::Previous,
            "seek" => Self::SeekMs(finite?.clamp(0.0, MAX_SEEK_MS)),
            "volume" => Self::Volume(finite?.clamp(0.0, 1.0)),
            "mute" => Self::Mute(finite.map(|v| v > 0.5)),
            _ => return None,
        })
    }

    /// Fixed script for this command. Only Rust-formatted numbers are inserted.
    pub fn script(self) -> String {
        let body = match self {
            Self::Play => {
                "if (api) { p.playVideo(); } if (v && v.paused) { v.play().catch(() => {}); } \
                 if (!api && (!v || v.paused)) { const b = document.querySelector('#play-pause-button, .play-pause-button'); if (b) b.click(); }"
                    .to_owned()
            }
            Self::Pause => {
                "if (api) { p.pauseVideo(); } if (v && !v.paused) { v.pause(); }"
                    .to_owned()
            }
            Self::Toggle => {
                "const playing = (api && p.getPlayerState() === 1) || (v && !v.paused); \
                 if (playing) { if (api) p.pauseVideo(); if (v) v.pause(); } \
                 else { if (api) p.playVideo(); if (v) v.play().catch(() => {}); }"
                    .to_owned()
            }
            Self::Next => {
                "if (api && typeof p.nextVideo === 'function') { p.nextVideo(); } \
                 else { const b = document.querySelector('.next-button'); if (b) b.click(); }"
                    .to_owned()
            }
            Self::Previous => {
                "const pos = v && isFinite(v.currentTime) ? v.currentTime : (api && typeof p.getCurrentTime === 'function' ? p.getCurrentTime() : 0); \
                 if (pos > 3) { if (api) p.seekTo(0, true); if (v) v.currentTime = 0; } \
                 else if (api && typeof p.previousVideo === 'function') { p.previousVideo(); } \
                 else { const b = document.querySelector('.previous-button'); if (b) b.click(); }"
                    .to_owned()
            }
            Self::SeekMs(ms) => {
                let sec = ms / 1000.0;
                format!("if (api) {{ p.seekTo({sec:.3}, true); }} if (v) {{ v.currentTime = {sec:.3}; }}")
            }
            Self::Volume(v) => {
                let level = (v * 100.0).round() as u8;
                let norm = (level as f64) / 100.0;
                if level > 0 {
                    format!(
                        "if (api) {{ p.setVolume({level}); if (p.isMuted()) p.unMute(); }} \
                         if (v) {{ v.volume = {norm:.2}; v.muted = false; }}"
                    )
                } else {
                    "if (api) { p.setVolume(0); } if (v) { v.volume = 0; }".to_owned()
                }
            }
            Self::Mute(Some(true)) => {
                "if (api) { p.mute(); } if (v) { v.muted = true; }".to_owned()
            }
            Self::Mute(Some(false)) => {
                "if (api) { p.unMute(); } if (v) { v.muted = false; }".to_owned()
            }
            Self::Mute(None) => {
                "const m = api ? p.isMuted() : (v ? v.muted : false); \
                 if (m) { if (api) p.unMute(); if (v) v.muted = false; } \
                 else { if (api) p.mute(); if (v) v.muted = true; }"
                    .to_owned()
            }
        };
        format!(
            "(() => {{ try {{ const p = document.getElementById('movie_player'); \
             const v = document.querySelector('video'); \
             const api = !!(p && typeof p.playVideo === 'function'); \
             if (!api && !v) {{ return false; }} {body} return true; \
             }} catch (_e) {{ return false; }} }})()"
        )
    }
}

pub fn valid_video_id(id: &str) -> bool {
    crate::player::valid_id(id)
}

pub fn valid_playlist_id(id: &str) -> bool {
    (2..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Official YouTube Music watch URL for a validated video (and playlist).
pub fn watch_url(video_id: &str, playlist_id: Option<&str>) -> Option<Url> {
    if !valid_video_id(video_id) {
        return None;
    }
    let mut url = Url::parse(YTM_HOME).ok()?.join("watch").ok()?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("v", video_id);
        if let Some(list) = playlist_id.filter(|id| valid_playlist_id(id)) {
            query.append_pair("list", list);
        }
    }
    Some(url)
}

/// Top-level navigations allowed in the session WebView: YouTube Music and
/// the official Google sign-in / consent pages. Everything else is refused.
pub fn is_allowed_navigation(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    matches!(
        host,
        "music.youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "accounts.youtube.com"
            | "consent.youtube.com"
            | "accounts.google.com"
            | "consent.google.com"
            | "gds.google.com"
            | "www.google.com"
    ) || is_regional_accounts_host(host)
}

/// `accounts.google.<tld>` used by the sign-in cookie handshake
/// (for example `accounts.google.fr` or `accounts.google.co.uk`).
fn is_regional_accounts_host(host: &str) -> bool {
    let Some(suffix) = host.strip_prefix("accounts.google.") else {
        return false;
    };
    !suffix.is_empty()
        && suffix.len() <= 6
        && suffix.split('.').count() <= 2
        && suffix.split('.').all(|label| {
            (2..=3).contains(&label.len()) && label.bytes().all(|b| b.is_ascii_lowercase())
        })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawSnapshot {
    ready: bool,
    has_api: bool,
    has_video: bool,
    signed_in: Option<bool>,
    host: String,
    video_id: String,
    title: String,
    artist: String,
    album: String,
    artwork: String,
    state: f64,
    position: f64,
    duration: f64,
    volume: f64,
    muted: bool,
    ad: bool,
}

/// Sanitized view of the official page state.
#[derive(Clone, Debug, PartialEq)]
pub struct YtmSnapshot {
    pub ready: bool,
    pub has_api: bool,
    pub has_video: bool,
    pub raw_state: i64,
    pub signed_in: Option<bool>,
    pub host: String,
    pub video_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_url: Option<String>,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub ad: bool,
}

fn clean_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn seconds_to_ms(value: f64) -> u64 {
    if value.is_finite() && value > 0.0 {
        (value.min(MAX_SEEK_MS / 1000.0) * 1000.0) as u64
    } else {
        0
    }
}

/// Parses the JSON produced by [`READ_SCRIPT`]. Returns `None` for anything
/// oversized or malformed.
pub fn parse_snapshot(json: &str) -> Option<YtmSnapshot> {
    if json.len() > MAX_SNAPSHOT_BYTES {
        return None;
    }
    let raw: RawSnapshot = serde_json::from_str(json).ok()?;
    let video_id = Some(raw.video_id).filter(|id| valid_video_id(id));
    let artwork_url = Url::parse(&raw.artwork)
        .ok()
        .filter(crate::https::is_allowed_thumbnail_url)
        .map(String::from);
    let status = match raw.state as i64 {
        1 => PlaybackStatus::Playing,
        2 => PlaybackStatus::Paused,
        3 | -1 => PlaybackStatus::Loading,
        0 => PlaybackStatus::Stopped,
        _ if video_id.is_some() => PlaybackStatus::Paused,
        _ => PlaybackStatus::Stopped,
    };
    let volume = if raw.volume.is_finite() {
        (raw.volume / 100.0).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    Some(YtmSnapshot {
        ready: raw.ready,
        has_api: raw.has_api,
        has_video: raw.has_video,
        raw_state: raw.state as i64,
        signed_in: raw.signed_in,
        host: clean_text(&raw.host),
        video_id,
        title: clean_text(&raw.title),
        artist: clean_text(&raw.artist),
        album: clean_text(&raw.album),
        artwork_url,
        status,
        position_ms: seconds_to_ms(raw.position),
        duration_ms: seconds_to_ms(raw.duration),
        volume,
        muted: raw.muted,
        ad: raw.ad,
    })
}

/// Fallback artwork from the official thumbnail host.
pub fn fallback_artwork(video_id: &str) -> Option<String> {
    valid_video_id(video_id).then(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn navigation_allowlist_is_closed() {
        for allowed in [
            "https://music.youtube.com/",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://accounts.google.com/ServiceLogin?service=youtube",
            "https://accounts.youtube.com/accounts/SetSID",
            "https://accounts.google.fr/accounts/SetSID",
            "https://accounts.google.co.uk/accounts/SetSID",
            "https://consent.youtube.com/m",
            "about:blank",
        ] {
            assert!(is_allowed_navigation(&url(allowed)), "{allowed}");
        }
        for refused in [
            "http://music.youtube.com/",
            "https://music.youtube.com:8443/",
            "https://user@music.youtube.com/",
            "https://evil.example/",
            "https://music.youtube.com.evil.example/",
            "https://accounts.google.evil.example/",
            "https://accounts.google.toolong/",
            "https://googleusercontent.com/",
            "file:///C:/Windows/win.ini",
        ] {
            assert!(!is_allowed_navigation(&url(refused)), "{refused}");
        }
    }

    #[test]
    fn watch_url_validates_identifiers() {
        assert_eq!(
            watch_url("dQw4w9WgXcQ", None).unwrap().as_str(),
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert_eq!(
            watch_url("dQw4w9WgXcQ", Some("PLabc_DEF-123"))
                .unwrap()
                .as_str(),
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=PLabc_DEF-123"
        );
        assert_eq!(
            watch_url("dQw4w9WgXcQ", Some("bad&list")).unwrap().as_str(),
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert!(watch_url("short", None).is_none());
        assert!(watch_url("dQw4w9WgXc'", None).is_none());
    }

    #[test]
    fn commands_are_fixed_templates() {
        assert_eq!(YtmCommand::parse("dance", None), None);
        assert_eq!(YtmCommand::parse("seek", None), None);
        assert_eq!(YtmCommand::parse("seek", Some(f64::NAN)), None);
        assert_eq!(
            YtmCommand::parse("seek", Some(-5.0)),
            Some(YtmCommand::SeekMs(0.0))
        );
        assert_eq!(
            YtmCommand::parse("volume", Some(7.0)),
            Some(YtmCommand::Volume(1.0))
        );
        let seek = YtmCommand::SeekMs(83_250.0).script();
        assert!(seek.contains("p.seekTo(83.250, true);"));
        let volume = YtmCommand::Volume(0.42).script();
        assert!(volume.contains("p.setVolume(42);"));
        for command in [
            YtmCommand::Play,
            YtmCommand::Pause,
            YtmCommand::Toggle,
            YtmCommand::Next,
            YtmCommand::Previous,
            YtmCommand::Mute(None),
        ] {
            let script = command.script();
            assert!(!script.contains("cookie"));
            assert!(!script.contains("localStorage"));
            assert!(script.starts_with("(() => {"));
        }
        assert!(!READ_SCRIPT.contains("cookie"));
        assert!(!READ_SCRIPT.contains("Storage"));
    }

    #[test]
    fn snapshot_parsing_is_strict_and_bounded() {
        let json = r#"{"ready":true,"signedIn":true,"videoId":"dQw4w9WgXcQ",
            "title":"Titre\u0007 test","artist":"Artiste","album":"Album",
            "artwork":"https://lh3.googleusercontent.com/abc=w544-h544",
            "state":1,"position":61.5,"duration":212.2,"volume":40,"muted":false,"ad":false}"#;
        let snap = parse_snapshot(json).unwrap();
        assert!(snap.ready);
        assert_eq!(snap.signed_in, Some(true));
        assert_eq!(snap.video_id.as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(snap.title, "Titre test");
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert_eq!(snap.position_ms, 61_500);
        assert_eq!(snap.duration_ms, 212_200);
        assert!((snap.volume - 0.4).abs() < f32::EPSILON);
        assert!(snap.artwork_url.is_some());

        let hostile = r#"{"ready":true,"videoId":"../../etc","artwork":"https://evil.example/a.jpg",
            "state":2,"position":-4,"duration":1e308,"volume":1e9,"title":"x"}"#;
        let snap = parse_snapshot(hostile).unwrap();
        assert_eq!(snap.video_id, None);
        assert_eq!(snap.artwork_url, None);
        assert_eq!(snap.position_ms, 0);
        assert_eq!(snap.duration_ms, 86_400_000);
        assert!((snap.volume - 1.0).abs() < f32::EPSILON);

        assert!(parse_snapshot("not json").is_none());
        assert!(parse_snapshot(r#"{"title":42}"#).is_none());
        let long = format!(r#"{{"title":"{}"}}"#, "a".repeat(40_000));
        assert!(parse_snapshot(&long).is_none());
        let medium = format!(r#"{{"title":"{}"}}"#, "é".repeat(1_000));
        assert_eq!(parse_snapshot(&medium).unwrap().title.chars().count(), 300);
    }

    #[test]
    fn fallback_artwork_uses_official_thumbnail_host() {
        let art = fallback_artwork("dQw4w9WgXcQ").unwrap();
        assert!(crate::https::is_allowed_thumbnail_url(&url(&art)));
        assert!(fallback_artwork("bad").is_none());
    }

    #[test]
    fn audio_quality_scripts_are_fixed_templates() {
        assert_eq!(AudioQuality::parse("max"), Some(AudioQuality::Max));
        assert_eq!(AudioQuality::parse("invalid"), None);
        assert!(AudioQuality::High.quality_script().contains("'large'"));
        assert!(AudioQuality::Low.quality_script().contains("'tiny'"));
        assert!(!AudioQuality::Max.quality_script().contains("cookie"));
        let load = load_video_script("dQw4w9WgXcQ").unwrap();
        assert!(load.contains("loadVideoById('dQw4w9WgXcQ')"));
        assert!(load_video_script("bad'id").is_none());
    }
}
