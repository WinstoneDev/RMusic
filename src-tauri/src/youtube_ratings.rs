//! Official YouTube Data API v3 rating helpers (`videos.getRating` / `videos.rate`, 0.5.2).
//!
//! Security & compliance invariants (02-GOOGLE.md):
//! - Production defaults to `youtube.readonly` (D14). Writing ratings requires an explicit
//!   opt-in consent profile (`OptInLikesWrite`, `youtube.force-ssl`) — never requested automatically.
//! - Closed host & path allowlist (`www.googleapis.com/youtube/v3/videos/getRating` and `/rate`).
//! - Only `like` and `none` are exposed for mutation (never `dislike` when removing a like).
//! - Rejects invalid/injected video IDs and never leaks tokens in errors or logs.

use serde::{Deserialize, Serialize};
use url::Url;

const API_BASE: &str = "https://www.googleapis.com/youtube/v3/videos";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoRating {
    Like,
    Dislike,
    None,
    #[default]
    Unknown,
}

/// Action allowed for explicit user-initiated rating mutations (never `dislike`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingAction {
    Like,
    None,
}

impl RatingAction {
    pub fn as_query_value(self) -> &'static str {
        match self {
            Self::Like => "like",
            Self::None => "none",
        }
    }
}

pub fn is_valid_video_id(id: &str) -> bool {
    let len = id.len();
    (6..=24).contains(&len)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn build_get_rating_url(video_ids: &[&str]) -> Option<Url> {
    if video_ids.is_empty() || video_ids.len() > 50 {
        return None;
    }
    if !video_ids.iter().all(|id| is_valid_video_id(id)) {
        return None;
    }
    let mut url = Url::parse(&format!("{API_BASE}/getRating")).ok()?;
    url.query_pairs_mut()
        .append_pair("id", &video_ids.join(","));
    Some(url)
}

pub fn build_rate_video_url(video_id: &str, action: RatingAction) -> Option<Url> {
    if !is_valid_video_id(video_id) {
        return None;
    }
    let mut url = Url::parse(&format!("{API_BASE}/rate")).ok()?;
    url.query_pairs_mut()
        .append_pair("id", video_id)
        .append_pair("rating", action.as_query_value());
    Some(url)
}

pub fn parse_get_rating_response(json: &str) -> Result<Vec<(String, VideoRating)>, &'static str> {
    #[derive(Deserialize)]
    struct RawResponse {
        items: Option<Vec<RawItem>>,
    }
    #[derive(Deserialize)]
    struct RawItem {
        #[serde(rename = "videoId")]
        video_id: String,
        rating: String,
    }
    let parsed: RawResponse = serde_json::from_str(json).map_err(|_| "invalid_rating_json")?;
    let mut out = Vec::new();
    for item in parsed.items.unwrap_or_default() {
        if !is_valid_video_id(&item.video_id) {
            continue;
        }
        let rating = match item.rating.as_str() {
            "like" => VideoRating::Like,
            "dislike" => VideoRating::Dislike,
            "none" => VideoRating::None,
            _ => VideoRating::Unknown,
        };
        out.push((item.video_id, rating));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_strict_get_rating_url_and_rejects_injection() {
        let ok = build_get_rating_url(&["dQw4w9WgXcQ", "abc123DEF45"]).expect("valid url");
        assert_eq!(
            ok.as_str(),
            "https://www.googleapis.com/youtube/v3/videos/getRating?id=dQw4w9WgXcQ%2Cabc123DEF45"
        );
        assert!(build_get_rating_url(&[]).is_none());
        assert!(build_get_rating_url(&["bad&rating=dislike"]).is_none());
        assert!(build_get_rating_url(&["../secret"]).is_none());
    }

    #[test]
    fn rate_url_allows_only_like_and_none() {
        let like_url = build_rate_video_url("dQw4w9WgXcQ", RatingAction::Like).expect("like");
        assert!(like_url.as_str().ends_with("id=dQw4w9WgXcQ&rating=like"));
        let none_url = build_rate_video_url("dQw4w9WgXcQ", RatingAction::None).expect("none");
        assert!(none_url.as_str().ends_with("id=dQw4w9WgXcQ&rating=none"));
        assert!(build_rate_video_url("x", RatingAction::Like).is_none());
    }

    #[test]
    fn parses_rating_response_and_preserves_unknown() {
        let body = r#"{"items":[{"videoId":"dQw4w9WgXcQ","rating":"like"},{"videoId":"abc123DEF45","rating":"none"},{"videoId":"xyz98765432","rating":"unexpected"}]}"#;
        let parsed = parse_get_rating_response(body).expect("parse ok");
        assert_eq!(
            parsed,
            vec![
                ("dQw4w9WgXcQ".into(), VideoRating::Like),
                ("abc123DEF45".into(), VideoRating::None),
                ("xyz98765432".into(), VideoRating::Unknown),
            ]
        );
    }
}
