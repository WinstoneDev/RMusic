//! MusicBrainz edition and homonym disambiguation helpers (`R04`).
//!
//! Security & privacy invariants:
//! - Strictly read-only, closed allowlist (`https://musicbrainz.org/ws/2/recording`).
//! - Never sends Google OAuth tokens, cookies, or user-identifying headers.
//! - Rejects ambiguous ties, homonym mismatches, edition mismatches (Live/Remix/Acoustic/
//!   Instrumental/Demo/Karaoke/Cover), and large duration discrepancies.

use crate::artist_credits::strip_trailing_topic;
use serde::{Deserialize, Serialize};
use url::Url;

const MB_HOST: &str = "musicbrainz.org";
const MB_RECORDING_PATH: &str = "/ws/2/recording";
const MAX_FIELD_CHARS: usize = 160;
const MAX_DURATION_DRIFT_MS: u64 = 5_000;
const MIN_SCORE_THRESHOLD: u8 = 85;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditionKind {
    Live,
    Remix,
    Acoustic,
    Instrumental,
    Remaster,
    Deluxe,
    Demo,
    Karaoke,
    Cover,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingCandidate {
    pub mbid: String,
    pub title: String,
    pub artist: String,
    pub score: u8,
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub disambiguation: String,
}

/// Validates that a URL targets only the official MusicBrainz recording search endpoint.
pub fn is_allowed_musicbrainz_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str() == Some(MB_HOST)
        && url.path() == MB_RECORDING_PATH
}

/// Builds a bounded HTTPS MusicBrainz recording lookup URL without any credentials.
pub fn build_recording_search_url(artist: &str, title: &str) -> Option<Url> {
    let clean_artist = strip_trailing_topic(artist);
    let clean_title = title.trim();
    if clean_artist.is_empty()
        || clean_title.is_empty()
        || clean_artist.chars().count() > MAX_FIELD_CHARS
        || clean_title.chars().count() > MAX_FIELD_CHARS
        || clean_artist.chars().any(char::is_control)
        || clean_title.chars().any(char::is_control)
    {
        return None;
    }
    let query = format!(
        "recording:\"{}\" AND artist:\"{}\"",
        escape_lucene(clean_title),
        escape_lucene(&clean_artist)
    );
    let mut url = Url::parse(&format!("https://{MB_HOST}{MB_RECORDING_PATH}")).ok()?;
    url.query_pairs_mut()
        .append_pair("query", &query)
        .append_pair("fmt", "json")
        .append_pair("limit", "5");
    is_allowed_musicbrainz_url(&url).then_some(url)
}

fn escape_lucene(value: &str) -> String {
    value
        .replace(['\\', '"'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Detects edition qualifiers inside a track title or disambiguation note.
pub fn detect_editions(text: &str) -> Vec<EditionKind> {
    let lower = text.to_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let mut out = Vec::new();
    let mut push = |kind: EditionKind| {
        if !out.contains(&kind) {
            out.push(kind);
        }
    };
    for token in &tokens {
        match *token {
            "live" | "concert" => push(EditionKind::Live),
            "remix" | "remixed" => push(EditionKind::Remix),
            "acoustic" | "unplugged" => push(EditionKind::Acoustic),
            "instrumental" => push(EditionKind::Instrumental),
            "remaster" | "remastered" => push(EditionKind::Remaster),
            "deluxe" => push(EditionKind::Deluxe),
            "demo" => push(EditionKind::Demo),
            "karaoke" => push(EditionKind::Karaoke),
            "cover" | "tribute" => push(EditionKind::Cover),
            _ => {}
        }
    }
    out
}

/// Returns true only when edition qualifiers are compatible.
/// Strict qualifiers (Live, Remix, Acoustic, Instrumental, Demo, Karaoke, Cover)
/// must match symmetrically; Remaster and Deluxe are treated as soft variants.
pub fn is_compatible_edition(expected_title: &str, candidate_title: &str) -> bool {
    let strict = [
        EditionKind::Live,
        EditionKind::Remix,
        EditionKind::Acoustic,
        EditionKind::Instrumental,
        EditionKind::Demo,
        EditionKind::Karaoke,
        EditionKind::Cover,
    ];
    let expected = detect_editions(expected_title);
    let candidate = detect_editions(candidate_title);
    strict
        .iter()
        .all(|kind| expected.contains(kind) == candidate.contains(kind))
}

fn normalize_cmp(value: &str) -> String {
    strip_trailing_topic(value)
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Selects a single verified recording candidate, or `None` when ambiguous,
/// homonymous, edition-mismatched, or outside duration tolerance.
pub fn select_verified_recording<'a>(
    expected_artist: &str,
    expected_title: &str,
    expected_duration_ms: Option<u64>,
    candidates: &'a [RecordingCandidate],
) -> Option<&'a RecordingCandidate> {
    let norm_artist = normalize_cmp(expected_artist);
    if norm_artist.is_empty() || expected_title.trim().is_empty() {
        return None;
    }

    let mut matching: Vec<&RecordingCandidate> = candidates
        .iter()
        .filter(|c| {
            if c.score < MIN_SCORE_THRESHOLD || c.mbid.trim().is_empty() {
                return false;
            }
            if normalize_cmp(&c.artist) != norm_artist {
                return false;
            }
            let cand_label = if c.disambiguation.trim().is_empty() {
                c.title.clone()
            } else {
                format!("{} ({})", c.title, c.disambiguation)
            };
            if !is_compatible_edition(expected_title, &cand_label) {
                return false;
            }
            if let (Some(exp_ms), Some(cand_ms)) = (expected_duration_ms, c.duration_ms) {
                if exp_ms.abs_diff(cand_ms) > MAX_DURATION_DRIFT_MS {
                    return false;
                }
            }
            true
        })
        .collect();

    matching.sort_by_key(|a| std::cmp::Reverse(a.score));
    let best = *matching.first()?;
    if let Some(second) = matching.get(1) {
        // Reject ambiguous ties with distinct MBIDs.
        if best.mbid != second.mbid && best.score.abs_diff(second.score) < 5 {
            return None;
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_accepts_only_musicbrainz_recording_search() {
        let ok = build_recording_search_url("Sufjan Stevens - Topic", "Futile Devices").unwrap();
        assert!(is_allowed_musicbrainz_url(&ok));
        assert!(!ok.as_str().contains("Topic"));
        assert!(build_recording_search_url("", "Title").is_none());
        assert!(build_recording_search_url("Artist", "Title\nBad").is_none());
        let bad = Url::parse("http://musicbrainz.org/ws/2/recording?query=a").unwrap();
        assert!(!is_allowed_musicbrainz_url(&bad));
        let evil = Url::parse("https://musicbrainz.org.evil.test/ws/2/recording").unwrap();
        assert!(!is_allowed_musicbrainz_url(&evil));
    }

    #[test]
    fn rejects_wrong_edition_and_accepts_remaster_variant() {
        assert!(!is_compatible_edition(
            "Futile Devices",
            "Futile Devices (Live)"
        ));
        assert!(!is_compatible_edition(
            "Futile Devices",
            "Futile Devices (Doveman Remix)"
        ));
        assert!(!is_compatible_edition(
            "Futile Devices",
            "Futile Devices (Karaoke Version)"
        ));
        assert!(is_compatible_edition(
            "Futile Devices (Doveman Remix)",
            "Futile Devices (Doveman Remix)"
        ));
        assert!(is_compatible_edition(
            "Comfortably Numb",
            "Comfortably Numb (2011 Remaster)"
        ));
    }

    #[test]
    fn rejects_homonyms_duration_drift_and_ambiguous_ties() {
        let cands = vec![
            RecordingCandidate {
                mbid: "mbid-wrong-artist".to_owned(),
                title: "Echoes".to_owned(),
                artist: "Other Band".to_owned(),
                score: 100,
                duration_ms: Some(180_000),
                disambiguation: String::new(),
            },
            RecordingCandidate {
                mbid: "mbid-live".to_owned(),
                title: "Echoes".to_owned(),
                artist: "Pink Floyd".to_owned(),
                score: 98,
                duration_ms: Some(180_000),
                disambiguation: "live at Pompeii".to_owned(),
            },
            RecordingCandidate {
                mbid: "mbid-drift".to_owned(),
                title: "Echoes".to_owned(),
                artist: "Pink Floyd".to_owned(),
                score: 96,
                duration_ms: Some(240_000),
                disambiguation: String::new(),
            },
            RecordingCandidate {
                mbid: "mbid-ok".to_owned(),
                title: "Echoes".to_owned(),
                artist: "Pink Floyd".to_owned(),
                score: 95,
                duration_ms: Some(182_000),
                disambiguation: String::new(),
            },
        ];
        let picked =
            select_verified_recording("Pink Floyd - Topic", "Echoes", Some(180_000), &cands)
                .unwrap();
        assert_eq!(picked.mbid, "mbid-ok");

        let tie = vec![
            RecordingCandidate {
                mbid: "mbid-1".to_owned(),
                title: "Echoes".to_owned(),
                artist: "Pink Floyd".to_owned(),
                score: 95,
                duration_ms: Some(180_000),
                disambiguation: String::new(),
            },
            RecordingCandidate {
                mbid: "mbid-2".to_owned(),
                title: "Echoes".to_owned(),
                artist: "Pink Floyd".to_owned(),
                score: 92,
                duration_ms: Some(180_000),
                disambiguation: String::new(),
            },
        ];
        assert!(select_verified_recording("Pink Floyd", "Echoes", Some(180_000), &tie).is_none());
    }
}
