use sha2::{Digest, Sha256};
use std::fmt;

pub const MAX_QUERY_CHARS: usize = 200;
pub const MAX_REF_CHARS: usize = 128;

/// Deterministic, non-reversible opaque track identity derived from a YouTube
/// video ID. It is also the reference shown to the Studio frontend, so a saved
/// reference can never point to a different track in a later session.
pub fn stable_track_id(video_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"rmusic:yt:");
    hasher.update(video_id.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(35);
    out.push_str("yt_");
    for byte in &digest[..16] {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiError {
    Invalid,
    Offline,
    Unavailable,
    /// Le service refuse la demande (vérification, trop de demandes).
    Blocked,
    Internal,
}

impl ApiError {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::Offline => "offline",
            Self::Unavailable => "unavailable",
            Self::Blocked => "blocked",
            Self::Internal => "internal",
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_code())
    }
}

impl std::error::Error for ApiError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_identity_is_stable_and_hides_the_video_id() {
        let id = stable_track_id("vid00000001");
        assert_eq!(id, stable_track_id("vid00000001"));
        assert_ne!(id, stable_track_id("vid00000002"));
        assert_eq!(id.len(), 35);
        assert!(id.starts_with("yt_") && !id.contains("vid"));
    }
}
