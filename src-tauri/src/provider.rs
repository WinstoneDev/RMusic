//! Common multisource provider contract for RMusic.
//!
//! Each music source (`local`, `youtube_music`, or future authorized providers)
//! exposes its real, verified capabilities. The Studio UI stays source-agnostic
//! and disables every control whose capability flag is `false`.

use serde::{Deserialize, Serialize};

/// Stable identifier of a music source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderId {
    #[default]
    Local,
    YoutubeMusic,
}

/// Real capabilities exposed by a music provider.
///
/// The frontend MUST strictly honor these flags and never present an
/// unsupported control as active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub search: bool,
    pub playlists: bool,
    pub play_pause: bool,
    pub previous: bool,
    pub next: bool,
    pub seek: bool,
    pub volume: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub lyrics: bool,
    pub queue_edit: bool,
    pub background_playback: bool,
    pub cover_art: bool,
    pub import_local: bool,
    pub uses_external_player_surface: bool,
}

impl ProviderCapabilities {
    /// Capabilities of the local pure-Rust audio engine.
    pub const LOCAL: Self = Self {
        search: true,
        playlists: false,
        play_pause: true,
        previous: true,
        next: true,
        seek: true,
        volume: true,
        shuffle: true,
        repeat: true,
        lyrics: true,
        queue_edit: true,
        background_playback: true,
        cover_art: true,
        import_local: true,
        uses_external_player_surface: false,
    };

    /// Honest capabilities of the YouTube Music web session bridge (D15).
    /// Playback runs in the hidden official `music.youtube.com` WebView using
    /// the user's own session; shuffle/repeat/lyrics remain disabled until bridged.
    pub const YOUTUBE_MUSIC: Self = Self {
        search: true,
        playlists: true,
        play_pause: true,
        previous: true,
        next: true,
        seek: true,
        volume: true,
        shuffle: false,
        repeat: false,
        lyrics: false,
        queue_edit: true,
        background_playback: true,
        cover_art: true,
        import_local: false,
        uses_external_player_surface: false,
    };

    /// Safe baseline when no source is active.
    pub const NONE: Self = Self {
        search: false,
        playlists: false,
        play_pause: false,
        previous: false,
        next: false,
        seek: false,
        volume: false,
        shuffle: false,
        repeat: false,
        lyrics: false,
        queue_edit: true,
        background_playback: false,
        cover_art: false,
        import_local: true,
        uses_external_player_surface: false,
    };
}

/// Capabilities map returned to the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct CapabilitiesMapDto {
    pub local: ProviderCapabilities,
    pub youtube_music: ProviderCapabilities,
}

impl Default for CapabilitiesMapDto {
    fn default() -> Self {
        Self {
            local: ProviderCapabilities::LOCAL,
            youtube_music: ProviderCapabilities::YOUTUBE_MUSIC,
        }
    }
}

/// Common trait implemented by every music source adapter.
pub trait MusicProvider: Send + Sync {
    /// Stable provider identifier.
    fn id(&self) -> ProviderId;

    /// Human-readable label shown to the user.
    fn display_name(&self) -> &'static str;

    /// Real capabilities supported by this provider.
    fn capabilities(&self) -> ProviderCapabilities;
}

/// Local audio library & native Rust decoding provider.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalAudioProvider;

impl MusicProvider for LocalAudioProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Local
    }

    fn display_name(&self) -> &'static str {
        "Bibliothèque locale"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::LOCAL
    }
}

/// YouTube Music catalog provider backed by YouTube Data API v3.
#[derive(Clone, Copy, Debug, Default)]
pub struct YouTubeMusicProvider;

impl MusicProvider for YouTubeMusicProvider {
    fn id(&self) -> ProviderId {
        ProviderId::YoutubeMusic
    }

    fn display_name(&self) -> &'static str {
        "YouTube Music"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::YOUTUBE_MUSIC
    }
}

/// Unified repeat mode across providers that support it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// Playback lifecycle status reported to the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
    Loading,
}

/// Source-independent track DTO exposed to Studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedTrackDto {
    pub track_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<String>,
    pub provider: ProviderId,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    pub availability: String,
    pub has_lyrics: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// Source-independent playback snapshot returned to Studio.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackStateDto {
    pub status: PlaybackStatus,
    pub active_provider: Option<ProviderId>,
    pub current_track: Option<UnifiedTrackDto>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub queue_index: Option<usize>,
    pub queue_len: usize,
    #[serde(default)]
    pub ended_seq: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_track_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_cause: Option<String>,
    /// Code d'échec de la lecture courante, à traduire par l'interface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    pub capabilities: ProviderCapabilities,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_provider_exposes_real_playback_capabilities() {
        let local = LocalAudioProvider;
        let caps = local.capabilities();
        assert_eq!(local.id(), ProviderId::Local);
        assert!(caps.play_pause);
        assert!(caps.seek);
        assert!(caps.volume);
        assert!(caps.lyrics);
        assert!(caps.background_playback);
        assert!(!caps.uses_external_player_surface);
    }

    #[test]
    fn youtube_provider_exposes_bridge_capabilities() {
        let yt = YouTubeMusicProvider;
        let caps = yt.capabilities();
        assert_eq!(yt.id(), ProviderId::YoutubeMusic);
        assert!(caps.search);
        assert!(caps.playlists);
        assert!(caps.play_pause);
        assert!(caps.previous);
        assert!(caps.next);
        assert!(caps.seek);
        assert!(caps.volume);
        assert!(caps.background_playback);
        assert!(!caps.uses_external_player_surface);
        assert!(!caps.shuffle);
        assert!(!caps.repeat);
        assert!(!caps.lyrics);
    }

    #[test]
    fn repeat_mode_cycles_in_order() {
        assert_eq!(RepeatMode::Off.cycle(), RepeatMode::All);
        assert_eq!(RepeatMode::All.cycle(), RepeatMode::One);
        assert_eq!(RepeatMode::One.cycle(), RepeatMode::Off);
    }
}
