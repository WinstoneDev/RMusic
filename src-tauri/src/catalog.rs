//! Catalogue musical public, lu sans compte (D25).
//!
//! Même principe que `innertube` : aucune clé, aucun cookie, aucun jeton. Le
//! service n'est pas documenté et peut changer ; un refus est affiché tel quel.

use crate::{
    api::ApiError,
    innertube::{read_bounded, text, StreamError},
};
use reqwest::{
    blocking::Client,
    header::{CONTENT_TYPE, ORIGIN, USER_AGENT},
};
use serde_json::{json, Value};

const API_BASE: &str = "https://music.youtube.com/youtubei/v1";
const SITE: &str = "https://music.youtube.com";
const CLIENT_NAME: &str = "WEB_REMIX";
const CLIENT_ID: &str = "67";
const CLIENT_VERSION: &str = "1.20261215.01.00";
const CLIENT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
/// Filtre « Titres » de la recherche.
const SONGS_FILTER: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA==";
const CHARTS_PAGE: &str = "FEmusic_charts";
const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_CONTINUATION_CHARS: usize = 8_192;
const MAX_PAGE_ITEMS: usize = 50;
const MAX_TRENDS: usize = 25;
const MAX_THUMBNAIL_WIDTH: u64 = 600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub available: bool,
    pub thumbnail_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogPage {
    pub tracks: Vec<CatalogTrack>,
    pub continuation: Option<String>,
}

/// Source de catalogue, remplaçable par une source factice dans les tests.
pub trait Catalog {
    fn search(&self, query: &str, continuation: Option<&str>) -> Result<CatalogPage, ApiError>;
    fn trends(&self, region: &str) -> Result<Vec<CatalogTrack>, ApiError>;
}

pub struct CatalogClient {
    http: Client,
}

impl CatalogClient {
    pub fn new() -> Result<Self, ApiError> {
        let http = crate::https::client_builder()
            .build()
            .map_err(|_| ApiError::Internal)?;
        Ok(Self { http })
    }

    fn post(&self, method: &str, region: &str, mut body: Value) -> Result<Value, ApiError> {
        body["context"] = json!({"client": {
            "clientName": CLIENT_NAME,
            "clientVersion": CLIENT_VERSION,
            "hl": "fr",
            "gl": region,
        }});
        let response = self
            .http
            .post(format!("{API_BASE}/{method}?prettyPrint=false"))
            .header(CONTENT_TYPE, "application/json")
            .header(ORIGIN, SITE)
            .header(USER_AGENT, CLIENT_USER_AGENT)
            .header("X-Youtube-Client-Name", CLIENT_ID)
            .header("X-Youtube-Client-Version", CLIENT_VERSION)
            .body(body.to_string())
            .send()
            .map_err(|_| ApiError::Offline)?;
        status_error(response.status().as_u16())?;
        let bytes = read_bounded(response, MAX_RESPONSE_BYTES).map_err(|error| match error {
            StreamError::Offline => ApiError::Offline,
            _ => ApiError::Internal,
        })?;
        serde_json::from_slice(&bytes).map_err(|_| ApiError::Internal)
    }
}

impl Catalog for CatalogClient {
    fn search(&self, query: &str, continuation: Option<&str>) -> Result<CatalogPage, ApiError> {
        let body = match continuation {
            Some(continuation) => json!({ "continuation": continuation }),
            None => json!({ "query": query, "params": SONGS_FILTER }),
        };
        parse_page(&self.post("search", "FR", body)?)
    }

    fn trends(&self, region: &str) -> Result<Vec<CatalogTrack>, ApiError> {
        let charts = self.post("browse", region, json!({ "browseId": CHARTS_PAGE }))?;
        let playlist = parse_chart_playlist(&charts).ok_or(ApiError::Unavailable)?;
        let page = self.post("browse", region, json!({ "browseId": playlist }))?;
        let mut tracks = parse_page(&page)?.tracks;
        tracks.truncate(MAX_TRENDS);
        Ok(tracks)
    }
}

fn status_error(status: u16) -> Result<(), ApiError> {
    match status {
        200 => Ok(()),
        401 | 403 | 429 => Err(ApiError::Blocked),
        500..=599 => Err(ApiError::Unavailable),
        _ => Err(ApiError::Internal),
    }
}

/// Relève tous les objets portant ce nom, dans l'ordre d'affichage. La mise en
/// page autour des titres change souvent, les objets eux-mêmes rarement.
fn collect<'a>(value: &'a Value, key: &str, found: &mut Vec<&'a Value>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| collect(item, key, found)),
        Value::Object(map) => {
            for (name, child) in map {
                if name == key {
                    found.push(child);
                } else {
                    collect(child, key, found);
                }
            }
        }
        _ => {}
    }
}

fn parse_page(value: &Value) -> Result<CatalogPage, ApiError> {
    if value.get("contents").is_none() && value.get("continuationContents").is_none() {
        return Err(ApiError::Internal);
    }
    let mut items = Vec::new();
    collect(value, "musicResponsiveListItemRenderer", &mut items);
    let mut next = Vec::new();
    collect(value, "nextContinuationData", &mut next);
    Ok(CatalogPage {
        tracks: items
            .into_iter()
            .filter_map(parse_track)
            .take(MAX_PAGE_ITEMS)
            .collect(),
        continuation: next
            .first()
            .and_then(|data| data["continuation"].as_str())
            .filter(|token| !token.is_empty() && token.len() <= MAX_CONTINUATION_CHARS)
            .map(str::to_owned),
    })
}

fn column_runs(item: &Value, column: usize) -> impl Iterator<Item = String> + '_ {
    item["flexColumns"][column]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|run| text(&run["text"]))
}

fn parse_track(item: &Value) -> Option<CatalogTrack> {
    let video_id = item["playlistItemData"]["videoId"].as_str()?;
    if !crate::player::valid_id(video_id) {
        return None;
    }
    let title: String = column_runs(item, 0).collect();
    if title.trim().is_empty() {
        return None;
    }
    // « Artiste et Artiste • Album • 3:45 » : seule la première partie est gardée.
    let artist: String = column_runs(item, 1)
        .take_while(|run| run.trim() != "•")
        .collect();
    let mut thumbnails = Vec::new();
    collect(&item["thumbnail"], "thumbnails", &mut thumbnails);
    let thumbnail_url = thumbnails
        .first()
        .and_then(|list| list.as_array())
        .into_iter()
        .flatten()
        .filter(|image| image["width"].as_u64().unwrap_or(0) <= MAX_THUMBNAIL_WIDTH)
        .max_by_key(|image| image["width"].as_u64().unwrap_or(0))
        .and_then(|image| image["url"].as_str())
        .map(str::to_owned);
    Some(CatalogTrack {
        video_id: video_id.to_owned(),
        title,
        artist,
        available: item["musicItemRendererDisplayPolicy"]
            != "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT",
        thumbnail_url,
    })
}

/// Première playlist de classement proposée : le top du pays demandé.
fn parse_chart_playlist(value: &Value) -> Option<String> {
    let mut cards = Vec::new();
    collect(value, "musicTwoRowItemRenderer", &mut cards);
    cards
        .iter()
        .filter_map(|card| card["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .find(|id| {
            id.starts_with("VLPL")
                && id.len() <= 64
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(video_id: &str, title: &str, subtitle: &[&str]) -> Value {
        let runs: Vec<Value> = subtitle.iter().map(|run| json!({ "text": run })).collect();
        json!({"musicResponsiveListItemRenderer": {
            "playlistItemData": {"videoId": video_id},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": title}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}}
            ],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [
                {"url": "https://yt3.googleusercontent.com/a=w60", "width": 60},
                {"url": "https://yt3.googleusercontent.com/a=w120", "width": 120},
                {"url": "https://yt3.googleusercontent.com/a=w1200", "width": 1200}
            ]}}}
        }})
    }

    #[test]
    fn reads_songs_artists_thumbnail_and_next_page() {
        let mut greyed = item("vid00000002", "Indispo", &["C"]);
        greyed["musicResponsiveListItemRenderer"]["musicItemRendererDisplayPolicy"] =
            json!("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT");
        let page = parse_page(&json!({"contents": {"any": [{"musicShelfRenderer": {
            "contents": [
                item("vid00000001", "Chanson", &["A", " et ", "B", " • ", "Album", " • ", "3:45"]),
                greyed,
                item("https://x", "Mauvais", &["C"]),
            ],
            "continuations": [{"nextContinuationData": {"continuation": "suite"}}]
        }}]}}))
        .unwrap();
        assert_eq!(page.tracks.len(), 2);
        assert_eq!(page.tracks[0].title, "Chanson");
        assert_eq!(page.tracks[0].artist, "A et B");
        assert!(page.tracks[0].available);
        assert!(!page.tracks[1].available);
        assert_eq!(
            page.tracks[0].thumbnail_url.as_deref(),
            Some("https://yt3.googleusercontent.com/a=w120")
        );
        assert_eq!(page.continuation.as_deref(), Some("suite"));
    }

    #[test]
    fn distinguishes_an_empty_result_from_an_unknown_answer() {
        assert!(parse_page(&json!({"contents": {}}))
            .unwrap()
            .tracks
            .is_empty());
        assert_eq!(parse_page(&json!({})), Err(ApiError::Internal));
    }

    #[test]
    fn refusal_is_reported_as_such() {
        assert_eq!(status_error(200), Ok(()));
        assert_eq!(status_error(429), Err(ApiError::Blocked));
        assert_eq!(status_error(503), Err(ApiError::Unavailable));
        assert_eq!(status_error(302), Err(ApiError::Internal));
    }

    #[test]
    fn chart_picks_a_plain_playlist_only() {
        let card = |id: &str| {
            json!({"musicTwoRowItemRenderer":
                {"navigationEndpoint": {"browseEndpoint": {"browseId": id}}}})
        };
        let page = json!({"contents": [card("UCartist"), card("VLPLx/../y"), card("VLPLok_1")]});
        assert_eq!(parse_chart_playlist(&page).as_deref(), Some("VLPLok_1"));
        assert_eq!(parse_chart_playlist(&json!({})), None);
    }

    #[test]
    #[ignore = "contacte le service réel"]
    fn live_catalog_answers_without_an_account() {
        let client = CatalogClient::new().unwrap();
        let first = client.search("daft punk", None).unwrap();
        assert!(first.tracks.len() >= 10);
        let second = client
            .search("daft punk", first.continuation.as_deref())
            .unwrap();
        assert!(!second.tracks.is_empty());
        assert_ne!(first.tracks[0].video_id, second.tracks[0].video_id);
        let trends = client.trends("FR").unwrap();
        assert!(trends.len() >= 10);
        assert!(trends.iter().all(|track| !track.artist.is_empty()));
        let thumbs = crate::https::ThumbnailFetcher::new().unwrap();
        assert!(thumbs
            .fetch_data_url(first.tracks[0].thumbnail_url.as_deref().unwrap())
            .is_some());
        println!("{} / {}", trends[0].title, trends[0].artist);
    }
}
