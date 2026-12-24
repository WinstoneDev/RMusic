//! Read-only music metadata enrichment using TheAudioDB (Jalon 6, 0.2.4.0).
//!
//! Security & privacy invariants:
//! - Requests run strictly in Rust over HTTPS with redirects and auto-proxies disabled.
//! - Closed host/path allowlist: only `https://www.theaudiodb.com/api/v1/json/2/search.php`.
//! - Never sends any Google OAuth token, cookie, or Authorization header.
//! - Uncertain artist matches are rejected (`None`) instead of showing wrong artwork/bio.
//! - Bounded response size (256 KiB), bounded field lengths, and bounded in-memory cache.

use base64::Engine as _;
use reqwest::{blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Read,
    sync::{Arc, Mutex},
    time::Duration,
};
use url::Url;

const API_HOST: &str = "www.theaudiodb.com";
const ARTWORK_HOSTS: &[&str] = &["www.theaudiodb.com", "r2.theaudiodb.com"];
const ARTIST_SEARCH_PATH: &str = "/api/v1/json/2/search.php";
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const MAX_ARTWORK_BYTES: usize = 256 * 1024;
const MAX_BIO_CHARS: usize = 1_200;
const MAX_FIELD_CHARS: usize = 160;
const MAX_CACHE_ENTRIES: usize = 128;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(6);

/// Safe artist DTO exposed to the Studio UI (never contains raw remote URLs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioArtistMetadata {
    pub name: String,
    pub genre: String,
    pub style: String,
    pub country: String,
    pub formed_year: Option<u16>,
    pub biography: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_data_uri: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistMetadata {
    pub name: String,
    pub genre: String,
    pub style: String,
    pub country: String,
    pub formed_year: Option<u16>,
    pub biography: String,
    pub thumb_url: Option<String>,
    pub banner_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawSearchResponse {
    artists: Option<Vec<RawArtist>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawArtist {
    #[serde(rename = "strArtist")]
    name: Option<String>,
    #[serde(rename = "strGenre")]
    genre: Option<String>,
    #[serde(rename = "strStyle")]
    style: Option<String>,
    #[serde(rename = "strCountry")]
    country: Option<String>,
    #[serde(rename = "intFormedYear")]
    formed_year: Option<String>,
    #[serde(rename = "strBiographyFR")]
    bio_fr: Option<String>,
    #[serde(rename = "strBiographyEN")]
    bio_en: Option<String>,
    #[serde(rename = "strArtistThumb")]
    thumb: Option<String>,
    #[serde(rename = "strArtistBanner")]
    banner: Option<String>,
}

/// Cleans common YouTube channel suffixes before matching an artist name.
pub fn normalize_artist_name(raw: &str) -> String {
    let mut cleaned = raw.trim().to_owned();
    for suffix in [" - Topic", " - topic", " VEVO", " Official", " Music"] {
        if let Some(stripped) = cleaned.strip_suffix(suffix) {
            cleaned = stripped.trim().to_owned();
        }
    }
    if let Some(idx) = cleaned.find('(') {
        let head = cleaned[..idx].trim();
        if !head.is_empty() {
            cleaned = head.to_owned();
        }
    }
    cleaned
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_FIELD_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn is_allowed_metadata_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str() == Some(API_HOST)
        && url.path() == ARTIST_SEARCH_PATH
}

pub fn is_allowed_artwork_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|h| ARTWORK_HOSTS.contains(&h))
}

pub fn artist_search_url(raw_artist: &str) -> Option<Url> {
    let normalized = normalize_artist_name(raw_artist);
    if normalized.len() < 2 {
        return None;
    }
    let mut url = Url::parse(&format!("https://{API_HOST}{ARTIST_SEARCH_PATH}")).ok()?;
    url.query_pairs_mut().append_pair("s", &normalized);
    is_allowed_metadata_url(&url).then_some(url)
}

fn clean_field(raw: Option<String>, max_chars: usize) -> String {
    raw.unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn validated_artwork(raw: Option<String>) -> Option<String> {
    let value = raw?.trim().to_owned();
    if value.is_empty() {
        return None;
    }
    Url::parse(&value)
        .ok()
        .filter(is_allowed_artwork_url)
        .map(String::from)
}

/// Parses a TheAudioDB artist search response, requiring an exact normalized
/// case-insensitive name match to prevent false-positive artwork or biographies.
pub fn parse_artist_response(json: &str, requested_artist: &str) -> Option<ArtistMetadata> {
    if json.len() > MAX_RESPONSE_BYTES {
        return None;
    }
    let expected = normalize_artist_name(requested_artist).to_lowercase();
    if expected.is_empty() {
        return None;
    }
    let parsed: RawSearchResponse = serde_json::from_str(json).ok()?;
    let artists = parsed.artists?;
    let matched = artists.into_iter().find(|item| {
        item.name
            .as_deref()
            .map(normalize_artist_name)
            .map(|n| n.to_lowercase() == expected)
            .unwrap_or(false)
    })?;
    let formed_year = matched
        .formed_year
        .as_deref()
        .and_then(|y| y.trim().parse::<u16>().ok())
        .filter(|&y| (1800..=2100).contains(&y));
    let bio_fr = clean_field(matched.bio_fr, MAX_BIO_CHARS);
    let biography = if !bio_fr.is_empty() {
        bio_fr
    } else {
        clean_field(matched.bio_en, MAX_BIO_CHARS)
    };
    Some(ArtistMetadata {
        name: clean_field(matched.name, MAX_FIELD_CHARS),
        genre: clean_field(matched.genre, MAX_FIELD_CHARS),
        style: clean_field(matched.style, MAX_FIELD_CHARS),
        country: clean_field(matched.country, MAX_FIELD_CHARS),
        formed_year,
        biography,
        thumb_url: validated_artwork(matched.thumb),
        banner_url: validated_artwork(matched.banner),
    })
}

/// Thread-safe, bounded-cache client for read-only artist metadata lookups.
#[derive(Clone)]
pub struct TheAudioDbClient {
    http: Client,
    cache: Arc<Mutex<HashMap<String, Option<ArtistMetadata>>>>,
}

impl TheAudioDbClient {
    pub fn new() -> Option<Self> {
        let http = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .no_proxy()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .ok()?;
        Some(Self {
            http,
            cache: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn lookup_artist(&self, raw_artist: &str) -> Option<ArtistMetadata> {
        let normalized = normalize_artist_name(raw_artist);
        let key = normalized.to_lowercase();
        if key.len() < 2 {
            return None;
        }
        if let Ok(cache) = self.cache.lock() {
            if let Some(hit) = cache.get(&key) {
                return hit.clone();
            }
        }
        let url = artist_search_url(&normalized)?;
        let result = self.fetch_and_parse(url, &normalized);
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() >= MAX_CACHE_ENTRIES {
                cache.clear();
            }
            cache.insert(key, result.clone());
        }
        result
    }

    pub fn lookup_artist_for_ui(&self, raw_artist: &str) -> Option<StudioArtistMetadata> {
        let meta = self.lookup_artist(raw_artist)?;
        let thumb_data_uri = meta
            .thumb_url
            .as_deref()
            .and_then(|raw| Url::parse(raw).ok())
            .filter(is_allowed_artwork_url)
            .and_then(|url| self.fetch_artwork_data_uri(&url));
        Some(StudioArtistMetadata {
            name: meta.name,
            genre: meta.genre,
            style: meta.style,
            country: meta.country,
            formed_year: meta.formed_year,
            biography: meta.biography,
            thumb_data_uri,
        })
    }

    fn fetch_artwork_data_uri(&self, url: &Url) -> Option<String> {
        if !is_allowed_artwork_url(url) {
            return None;
        }
        let response = self.http.get(url.clone()).send().ok()?;
        if !response.status().is_success() {
            return None;
        }
        let mut buf = Vec::new();
        response
            .take((MAX_ARTWORK_BYTES + 1) as u64)
            .read_to_end(&mut buf)
            .ok()?;
        if buf.len() > MAX_ARTWORK_BYTES || buf.len() < 12 {
            return None;
        }
        let mime = detect_image_mime(&buf)?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(&buf);
        Some(format!("data:{mime};base64,{encoded}"))
    }

    fn fetch_and_parse(&self, url: Url, artist: &str) -> Option<ArtistMetadata> {
        let response = self.http.get(url).send().ok()?;
        if !response.status().is_success() {
            return None;
        }
        let mut buf = Vec::new();
        response
            .take((MAX_RESPONSE_BYTES + 1) as u64)
            .read_to_end(&mut buf)
            .ok()?;
        if buf.len() > MAX_RESPONSE_BYTES {
            return None;
        }
        let body = std::str::from_utf8(&buf).ok()?;
        parse_artist_response(body, artist)
    }
}

fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_youtube_artist_suffixes() {
        assert_eq!(
            normalize_artist_name("Sufjan Stevens - Topic"),
            "Sufjan Stevens"
        );
        assert_eq!(normalize_artist_name("DaftPunkVEVO"), "DaftPunkVEVO");
        assert_eq!(normalize_artist_name("Stromae Official"), "Stromae");
        assert_eq!(normalize_artist_name("Pink Floyd (Live)"), "Pink Floyd");
    }

    #[test]
    fn allowlist_is_strict_and_https_only() {
        let ok = artist_search_url("Sufjan Stevens - Topic").unwrap();
        assert!(is_allowed_metadata_url(&ok));
        assert!(ok.as_str().contains("search.php?s=Sufjan+Stevens"));

        for refused in [
            "http://www.theaudiodb.com/api/v1/json/2/search.php?s=a",
            "https://www.theaudiodb.com:8443/api/v1/json/2/search.php?s=a",
            "https://www.theaudiodb.com/api/v1/json/2/other.php?s=a",
            "https://evil.example/api/v1/json/2/search.php?s=a",
        ] {
            let url = Url::parse(refused).unwrap();
            assert!(!is_allowed_metadata_url(&url), "{refused}");
        }
        assert!(is_allowed_artwork_url(
            &Url::parse("https://r2.theaudiodb.com/images/media/artist/thumb/abc.jpg").unwrap()
        ));
        assert!(!is_allowed_artwork_url(
            &Url::parse("https://evil.example/thumb.jpg").unwrap()
        ));
    }

    #[test]
    fn parses_exact_match_and_rejects_ambiguous_or_hostile_data() {
        let json = r#"{
          "artists": [
            {
              "strArtist": "Sufjan Stevens",
              "strGenre": "Indie Folk",
              "strStyle": "Chamber Pop",
              "strCountry": "USA",
              "intFormedYear": "1999",
              "strBiographyFR": "",
              "strBiographyEN": "American singer-songwriter.",
              "strArtistThumb": "https://r2.theaudiodb.com/images/thumb.jpg",
              "strArtistBanner": "https://evil.example/banner.jpg"
            }
          ]
        }"#;
        let meta = parse_artist_response(json, "Sufjan Stevens - Topic").unwrap();
        assert_eq!(meta.name, "Sufjan Stevens");
        assert_eq!(meta.genre, "Indie Folk");
        assert_eq!(meta.formed_year, Some(1999));
        assert_eq!(meta.biography, "American singer-songwriter.");
        assert!(meta.thumb_url.is_some());
        assert!(meta.banner_url.is_none());

        // Mismatch must be refused instead of showing wrong artist.
        assert!(parse_artist_response(json, "Daft Punk").is_none());
        assert!(parse_artist_response("not json", "Sufjan Stevens").is_none());
        let oversized = format!(
            r#"{{"artists":[{{"strArtist":"{}"}}]}}"#,
            "a".repeat(MAX_RESPONSE_BYTES)
        );
        assert!(parse_artist_response(&oversized, "a").is_none());
    }
}
