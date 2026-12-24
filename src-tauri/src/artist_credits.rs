//! Structured artist credit parsing and `- Topic` normalization (0.5.1).
//!
//! Guarantees from 03-EXPERIENCE.md:
//! - Strips only the trailing standalone ` - Topic` suffix (case/whitespace normalized)
//!   on the enriched artist display name; never alters the raw official YouTube channel field.
//! - Recognizes `feat.`, `ft.`, `featuring` (parenthesized or standalone) as structured cues.
//! - Never blindly splits on `&`, `+`, `x`, `-`, `,`, or `/` so compound names like
//!   `AC/DC`, `Jay-Z`, `A-ha`, `Earth, Wind & Fire`, `Florence + The Machine`,
//!   `Tyler, The Creator`, and non-Latin names remain intact.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreditRole {
    Primary,
    Featured,
    Remixer,
    Producer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistCredit {
    pub artist_id: String,
    pub name: String,
    pub role: CreditRole,
    pub order: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
}

/// Deterministic opaque artist identifier based on normalized display name
/// (and optional external authority ID to distinguish homonyms).
pub fn stable_artist_id(name: &str, external_id: Option<&str>) -> String {
    let mut hasher = Sha256::new();
    let norm = name.trim().to_lowercase();
    if let Some(ext) = external_id.map(str::trim).filter(|s| !s.is_empty()) {
        hasher.update(b"ext:");
        hasher.update(ext.as_bytes());
    } else {
        hasher.update(b"name:");
        hasher.update(norm.as_bytes());
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(20);
    out.push_str("art_");
    for byte in &digest[..8] {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Removes ONLY a trailing standalone ` - Topic` suffix (case/whitespace normalized)
/// for enriched artist display. Internal occurrences (e.g. `"Topic Radio"`) are kept.
pub fn strip_trailing_topic(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Collapse trailing whitespace around hyphen before checking `topic`
    let lower = trimmed.to_lowercase();
    if let Some(pos) = lower.rfind("topic") {
        let after = trimmed[pos + 5..].trim();
        if after.is_empty() {
            let before_topic = trimmed[..pos].trim_end();
            if let Some(stripped_dash) = before_topic
                .strip_suffix('-')
                .or_else(|| before_topic.strip_suffix('–'))
                .or_else(|| before_topic.strip_suffix('—'))
            {
                // Require whitespace before the dash so hyphenated names like `Foo-Topic` stay intact
                let has_sep_before = before_topic
                    .chars()
                    .rev()
                    .nth(1)
                    .is_some_and(char::is_whitespace);
                if has_sep_before {
                    let result = stripped_dash.trim_end();
                    if !result.is_empty() {
                        return result.to_owned();
                    }
                }
            }
        }
    }
    trimmed.to_owned()
}

/// Parses `feat.` / `ft.` / `featuring` cues from a track title without altering
/// compound names or blindly splitting on punctuation.
/// Returns `(display_title, featured_names)`.
pub fn extract_featured_from_title(raw_title: &str) -> (String, Vec<String>) {
    let title = raw_title.trim();
    if title.is_empty() {
        return (String::new(), Vec::new());
    }

    // 1. Check parenthesized / bracketed groups: `(feat. A & B)` or `[ft. A]`
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut search_from = 0;
        while let Some(rel_start) = title[search_from..].find(open) {
            let start = search_from + rel_start;
            let Some(rel_end) = title[start + 1..].find(close) else {
                break;
            };
            let end = start + 1 + rel_end;
            let inner = title[start + 1..end].trim();
            if let Some(rest) = strip_feat_prefix(inner) {
                let featured = split_feat_list(rest);
                if !featured.is_empty() {
                    let before = title[..start].trim_end();
                    let after = title[end + 1..].trim_start();
                    let clean_title = if after.is_empty() {
                        before.to_owned()
                    } else {
                        format!("{before} {after}")
                    };
                    return (clean_title.trim().to_owned(), featured);
                }
            }
            search_from = end + 1;
        }
    }

    // 2. Check standalone ` feat. ...` / ` ft. ...` / ` featuring ...` outside parentheses
    let lower = title.to_lowercase();
    for marker in [" featuring ", " feat. ", " feat ", " ft. ", " ft "] {
        if let Some(pos) = lower.find(marker) {
            let before = title[..pos].trim_end();
            let raw_after = title[pos + marker.len()..].trim();
            // Stop at a trailing `(` or ` - ` (e.g. remix/live suffix)
            let feat_part = raw_after
                .split(" (")
                .next()
                .unwrap_or(raw_after)
                .split(" [")
                .next()
                .unwrap_or(raw_after)
                .split(" - ")
                .next()
                .unwrap_or(raw_after)
                .trim();
            let featured = split_feat_list(feat_part);
            if !before.is_empty() && !featured.is_empty() {
                return (before.to_owned(), featured);
            }
        }
    }

    (title.to_owned(), Vec::new())
}

fn strip_feat_prefix(inner: &str) -> Option<&str> {
    let lower = inner.to_lowercase();
    for prefix in ["featuring ", "feat. ", "feat ", "ft. ", "ft "] {
        if lower.starts_with(prefix) {
            let rest = inner[prefix.len()..].trim();
            if !rest.is_empty() {
                return Some(rest);
            }
        }
    }
    None
}

/// Splits a featured list carefully ONLY inside a verified `feat.` segment.
fn split_feat_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let normalized = raw.replace(" & ", ", ").replace(" and ", ", ");
    for part in normalized.split(',') {
        let name = part.trim();
        if !name.is_empty() {
            out.push(name.to_owned());
        }
    }
    out
}

/// Builds ordered structured credits from a primary channel/artist string and track title.
pub fn build_credits(raw_primary_channel: &str, raw_title: &str) -> (String, Vec<ArtistCredit>) {
    let primary_name = strip_trailing_topic(raw_primary_channel);
    let (display_title, featured_names) = extract_featured_from_title(raw_title);
    let mut credits = Vec::new();
    if !primary_name.is_empty() {
        credits.push(ArtistCredit {
            artist_id: stable_artist_id(&primary_name, None),
            name: primary_name.clone(),
            role: CreditRole::Primary,
            order: 0,
            external_id: None,
        });
    }
    for feat in featured_names {
        if credits.iter().any(|c| c.name.eq_ignore_ascii_case(&feat)) {
            continue;
        }
        let order = credits.len();
        credits.push(ArtistCredit {
            artist_id: stable_artist_id(&feat, None),
            name: feat,
            role: CreditRole::Featured,
            order,
            external_id: None,
        });
    }
    (display_title, credits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_only_trailing_standalone_topic_suffix() {
        assert_eq!(strip_trailing_topic("Alta - Topic"), "Alta");
        assert_eq!(strip_trailing_topic("Alta   -   TOPIC  "), "Alta");
        assert_eq!(strip_trailing_topic("Topic Radio"), "Topic Radio");
        assert_eq!(
            strip_trailing_topic("My Topic Band - Topic"),
            "My Topic Band"
        );
        assert_eq!(strip_trailing_topic("Foo-Topic"), "Foo-Topic");
    }

    #[test]
    fn preserves_compound_and_international_artist_names() {
        for name in [
            "AC/DC",
            "Jay-Z",
            "A-ha",
            "Earth, Wind & Fire",
            "Florence + The Machine",
            "Tyler, The Creator",
            "宇多田ヒカル",
            "Björk",
        ] {
            let (_title, credits) = build_credits(name, "Horizon");
            assert_eq!(credits.len(), 1, "must not split {name}");
            assert_eq!(credits[0].name, name);
            assert_eq!(credits[0].role, CreditRole::Primary);
        }
    }

    #[test]
    fn extracts_two_distinct_featured_artists() {
        let (title, credits) = build_credits("Alta - Topic", "Horizon (feat. Lyra, Orion)");
        assert_eq!(title, "Horizon");
        assert_eq!(credits.len(), 3);
        assert_eq!(credits[0].name, "Alta");
        assert_eq!(credits[0].role, CreditRole::Primary);
        assert_eq!(credits[1].name, "Lyra");
        assert_eq!(credits[1].role, CreditRole::Featured);
        assert_eq!(credits[2].name, "Orion");
        assert_eq!(credits[2].role, CreditRole::Featured);
        assert_ne!(credits[1].artist_id, credits[2].artist_id);
    }

    #[test]
    fn preserves_remix_suffix_after_feat() {
        let (title, credits) = build_credits("Alta", "Horizon (feat. Lyra) (Live)");
        assert_eq!(title, "Horizon (Live)");
        assert_eq!(credits.len(), 2);
        assert_eq!(credits[1].name, "Lyra");
    }

    #[test]
    fn distinguishes_homonyms_with_external_id() {
        let id_a = stable_artist_id("Nova", Some("mbid_111"));
        let id_b = stable_artist_id("Nova", Some("mbid_222"));
        assert_ne!(id_a, id_b);
        assert!(id_a.starts_with("art_"));
    }
}
