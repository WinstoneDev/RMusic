//! Official YouTube Data API v3 library URL builders (0.5.3).
//!
//! Strictly read-only, closed host/path allowlist, bounded `maxResults` and validated `regionCode`.
//! These lists preserve provider order and provenance; they are NEVER mixed into RMusic's
//! independent recommendation scoring (04-ACCUEIL.md).

use url::Url;

const API_HOST: &str = "https://www.googleapis.com/youtube/v3";

fn clamp_max_results(max_results: u8) -> u8 {
    max_results.clamp(1, 50)
}

fn valid_page_token(token: &str) -> bool {
    let t = token.trim();
    !t.is_empty()
        && t.len() <= 256
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'=')
}

pub fn build_liked_videos_url(max_results: u8, page_token: Option<&str>) -> Option<Url> {
    let mut url = Url::parse(&format!("{API_HOST}/videos")).ok()?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("part", "snippet")
            .append_pair("myRating", "like")
            .append_pair("maxResults", &clamp_max_results(max_results).to_string());
        if let Some(tok) = page_token {
            if !valid_page_token(tok) {
                return None;
            }
            pairs.append_pair("pageToken", tok.trim());
        }
    }
    Some(url)
}

pub fn build_subscriptions_url(max_results: u8, page_token: Option<&str>) -> Option<Url> {
    let mut url = Url::parse(&format!("{API_HOST}/subscriptions")).ok()?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("part", "snippet")
            .append_pair("mine", "true")
            .append_pair("maxResults", &clamp_max_results(max_results).to_string());
        if let Some(tok) = page_token {
            if !valid_page_token(tok) {
                return None;
            }
            pairs.append_pair("pageToken", tok.trim());
        }
    }
    Some(url)
}

pub fn build_music_trends_url(region_code: &str, max_results: u8) -> Option<Url> {
    let region = region_code.trim().to_ascii_uppercase();
    if region.len() != 2 || !region.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let mut url = Url::parse(&format!("{API_HOST}/videos")).ok()?;
    url.query_pairs_mut()
        .append_pair("part", "snippet")
        .append_pair("chart", "mostPopular")
        .append_pair("regionCode", &region)
        .append_pair("videoCategoryId", "10")
        .append_pair("maxResults", &clamp_max_results(max_results).to_string());
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_liked_videos_url_with_clamped_limit() {
        let url = build_liked_videos_url(99, Some("CAoQAA")).expect("valid");
        let s = url.as_str();
        assert!(s.contains("myRating=like"));
        assert!(s.contains("maxResults=50"));
        assert!(s.contains("pageToken=CAoQAA"));
        assert!(build_liked_videos_url(10, Some("bad token!")).is_none());
    }

    #[test]
    fn builds_subscriptions_url() {
        let url = build_subscriptions_url(25, None).expect("valid");
        assert!(url.as_str().contains("mine=true"));
        assert!(url.as_str().contains("maxResults=25"));
    }

    #[test]
    fn builds_trends_url_and_validates_region_code() {
        let url = build_music_trends_url("fr", 20).expect("valid");
        assert!(url.as_str().contains("chart=mostPopular"));
        assert!(url.as_str().contains("regionCode=FR"));
        assert!(url.as_str().contains("videoCategoryId=10"));
        assert!(build_music_trends_url("FRANCE", 10).is_none());
        assert!(build_music_trends_url("1A", 10).is_none());
    }
}
