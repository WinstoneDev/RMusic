use crate::auth::{AuthError, SessionStore};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fmt, time::Instant};
use url::Url;

/// Deterministic, non-reversible opaque track identity derived from a YouTube
/// video ID so favorites and history never depend on ephemeral `track_ref`
/// values or expose raw video IDs to the Studio frontend.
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

pub const YOUTUBE_API_BASE: &str = "https://www.googleapis.com/youtube/v3";
pub const MAX_QUERY_CHARS: usize = 200;
pub const MAX_TEXT_CHARS: usize = 512;
pub const MAX_REF_CHARS: usize = 128;
pub const MAX_PAGE_SIZE: u8 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiError {
    Invalid,
    Canceled,
    SignedOut,
    Offline,
    Quota,
    Unavailable,
    Player,
    Internal,
}

impl ApiError {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::Canceled => "canceled",
            Self::SignedOut => "signed_out",
            Self::Offline => "offline",
            Self::Quota => "quota",
            Self::Unavailable => "unavailable",
            Self::Player => "player",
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

impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::Canceled => Self::Canceled,
            AuthError::SignedOut | AuthError::Expired | AuthError::AccessDenied => Self::SignedOut,
            AuthError::InvalidState
            | AuthError::Replay
            | AuthError::InvalidScope
            | AuthError::InvalidResponse => Self::Invalid,
            AuthError::Io => Self::Offline,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackAvailability {
    Candidate,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackItem {
    pub track_ref: String,
    pub track_id: Option<String>,
    pub title: String,
    pub channel: String,
    pub availability: TrackAvailability,
    pub thumbnail_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistItem {
    pub playlist_ref: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelItem {
    pub channel_ref: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Transport abstraction so T08 remains fully testable offline.
/// Production implementations must enforce HTTPS, disable redirects, and never
/// log URLs or Authorization headers.
pub trait HttpTransport {
    fn get(&self, url: &Url, bearer_header: &str) -> Result<HttpResponse, ApiError>;
}

pub trait ApiSession {
    fn authorize(&mut self, now: Instant) -> Result<(u64, String), ApiError>;
    fn validate_generation(&mut self, generation: u64) -> Result<(), ApiError>;
}

impl ApiSession for SessionStore {
    fn authorize(&mut self, now: Instant) -> Result<(u64, String), ApiError> {
        let bearer = self.active_token(now)?.bearer_header_value(now)?;
        Ok((self.generation(), bearer))
    }

    fn validate_generation(&mut self, generation: u64) -> Result<(), ApiError> {
        if self.is_generation_current(generation) {
            Ok(())
        } else {
            Err(ApiError::Canceled)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CursorKind {
    Search { query: String },
    Playlists,
    PlaylistTracks { playlist_id: String },
    LikedVideos,
    Subscriptions,
}

#[derive(Clone, Debug)]
struct CursorEntry {
    generation: u64,
    kind: CursorKind,
    page_token: String,
}

#[derive(Clone, Debug)]
struct RefEntry {
    generation: u64,
    id: String,
}

/// Builds validated YouTube Data API v3 HTTPS URLs (strictly the 3 methods
/// permitted by D13).
pub fn build_search_url(
    query: &str,
    max_results: u8,
    page_token: Option<&str>,
) -> Result<Url, ApiError> {
    let query = query.trim();
    if query.is_empty()
        || query.chars().count() > MAX_QUERY_CHARS
        || !(1..=MAX_PAGE_SIZE).contains(&max_results)
    {
        return Err(ApiError::Invalid);
    }
    let mut url = base_url("search")?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("part", "snippet")
            .append_pair("type", "video")
            .append_pair("videoEmbeddable", "true")
            .append_pair("videoSyndicated", "true")
            .append_pair("maxResults", &max_results.to_string())
            .append_pair("q", query);
        if let Some(token) = page_token {
            pairs.append_pair("pageToken", validate_page_token(token)?);
        }
    }
    Ok(url)
}

pub fn build_playlists_url(max_results: u8, page_token: Option<&str>) -> Result<Url, ApiError> {
    if !(1..=MAX_PAGE_SIZE).contains(&max_results) {
        return Err(ApiError::Invalid);
    }
    let mut url = base_url("playlists")?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("part", "snippet")
            .append_pair("mine", "true")
            .append_pair("maxResults", &max_results.to_string());
        if let Some(token) = page_token {
            pairs.append_pair("pageToken", validate_page_token(token)?);
        }
    }
    Ok(url)
}

pub fn build_playlist_items_url(
    playlist_id: &str,
    max_results: u8,
    page_token: Option<&str>,
) -> Result<Url, ApiError> {
    if !valid_resource_id(playlist_id) || !(1..=MAX_PAGE_SIZE).contains(&max_results) {
        return Err(ApiError::Invalid);
    }
    let mut url = base_url("playlistItems")?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("part", "snippet,contentDetails")
            .append_pair("playlistId", playlist_id)
            .append_pair("maxResults", &max_results.to_string());
        if let Some(token) = page_token {
            pairs.append_pair("pageToken", validate_page_token(token)?);
        }
    }
    Ok(url)
}

/// Stateful in-memory YouTube Data API v3 client that issues opaque references
/// and cursors bound to the active session generation.
#[derive(Clone, Default)]
pub struct YoutubeClient {
    next_id: u64,
    cached_generation: u64,
    track_refs: HashMap<String, RefEntry>,
    playlist_refs: HashMap<String, RefEntry>,
    cursors: HashMap<String, CursorEntry>,
}

impl YoutubeClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn purge(&mut self) {
        self.track_refs.clear();
        self.playlist_refs.clear();
        self.cursors.clear();
    }

    pub fn resolve_track_id(&self, generation: u64, track_ref: &str) -> Result<&str, ApiError> {
        if !valid_opaque_ref(track_ref) {
            return Err(ApiError::Invalid);
        }
        let entry = self.track_refs.get(track_ref).ok_or(ApiError::Invalid)?;
        if entry.generation != generation {
            return Err(ApiError::SignedOut);
        }
        if entry.id.is_empty() {
            return Err(ApiError::Unavailable);
        }
        Ok(&entry.id)
    }

    pub fn search<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        query: &str,
        cursor: Option<&str>,
        max_results: u8,
        now: Instant,
    ) -> Result<Page<TrackItem>, ApiError> {
        let query = query.trim();
        let (generation, bearer) = self.authorize(session, now)?;
        let page_token = match cursor {
            Some(reference) => {
                let entry = self.take_cursor(reference, generation)?;
                match entry.kind {
                    CursorKind::Search { query: saved } if saved == query => Some(entry.page_token),
                    _ => return Err(ApiError::Invalid),
                }
            }
            None => None,
        };
        let url = build_search_url(query, max_results, page_token.as_deref())?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let items = json["items"]
            .as_array()
            .ok_or(ApiError::Internal)?
            .iter()
            .map(|item| {
                let video_id = item["id"]["videoId"]
                    .as_str()
                    .filter(|id| valid_resource_id(id));
                let title =
                    clean_snippet_text(item["snippet"]["title"].as_str().unwrap_or_default());
                let channel = clean_snippet_text(
                    item["snippet"]["channelTitle"].as_str().unwrap_or_default(),
                );
                let thumbnail_url = extract_thumbnail(&item["snippet"]);
                let (track_ref, track_id, availability) = match video_id {
                    Some(id) => (
                        self.mint_track_ref(generation, id),
                        Some(stable_track_id(id)),
                        TrackAvailability::Candidate,
                    ),
                    None => (
                        self.mint_unavailable_ref(generation),
                        None,
                        TrackAvailability::Unavailable,
                    ),
                };
                TrackItem {
                    track_ref,
                    track_id,
                    title,
                    channel,
                    availability,
                    thumbnail_url,
                }
            })
            .collect();
        let next = self.mint_next_cursor(
            generation,
            &json,
            CursorKind::Search {
                query: query.to_owned(),
            },
        );
        Ok(Page { items, next })
    }

    pub fn playlists<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        cursor: Option<&str>,
        max_results: u8,
        now: Instant,
    ) -> Result<Page<PlaylistItem>, ApiError> {
        let (generation, bearer) = self.authorize(session, now)?;
        let page_token = match cursor {
            Some(reference) => {
                let entry = self.take_cursor(reference, generation)?;
                match entry.kind {
                    CursorKind::Playlists => Some(entry.page_token),
                    _ => return Err(ApiError::Invalid),
                }
            }
            None => None,
        };
        let url = build_playlists_url(max_results, page_token.as_deref())?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let items = json["items"]
            .as_array()
            .ok_or(ApiError::Internal)?
            .iter()
            .filter_map(|item| {
                let id = item["id"].as_str().filter(|id| valid_resource_id(id))?;
                let title =
                    clean_snippet_text(item["snippet"]["title"].as_str().unwrap_or_default());
                let thumbnail_url = extract_thumbnail(&item["snippet"]);
                Some(PlaylistItem {
                    playlist_ref: self.mint_playlist_ref(generation, id),
                    title,
                    thumbnail_url,
                })
            })
            .collect();
        let next = self.mint_next_cursor(generation, &json, CursorKind::Playlists);
        Ok(Page { items, next })
    }

    pub fn playlist_tracks<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        playlist_ref: &str,
        cursor: Option<&str>,
        max_results: u8,
        now: Instant,
    ) -> Result<Page<TrackItem>, ApiError> {
        if !valid_opaque_ref(playlist_ref) {
            return Err(ApiError::Invalid);
        }
        let (generation, bearer) = self.authorize(session, now)?;
        let playlist_id = self
            .playlist_refs
            .get(playlist_ref)
            .ok_or(ApiError::Invalid)
            .and_then(|entry| {
                if entry.generation == generation {
                    Ok(entry.id.clone())
                } else {
                    Err(ApiError::SignedOut)
                }
            })?;
        let page_token = match cursor {
            Some(reference) => {
                let entry = self.take_cursor(reference, generation)?;
                match entry.kind {
                    CursorKind::PlaylistTracks { playlist_id: saved } if saved == playlist_id => {
                        Some(entry.page_token)
                    }
                    _ => return Err(ApiError::Invalid),
                }
            }
            None => None,
        };
        let url = build_playlist_items_url(&playlist_id, max_results, page_token.as_deref())?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let items = json["items"]
            .as_array()
            .ok_or(ApiError::Internal)?
            .iter()
            .map(|item| {
                let raw_title = item["snippet"]["title"].as_str().unwrap_or_default();
                let video_id = item["contentDetails"]["videoId"]
                    .as_str()
                    .or_else(|| item["snippet"]["resourceId"]["videoId"].as_str())
                    .filter(|id| valid_resource_id(id));
                let unavailable = raw_title == "Deleted video"
                    || raw_title == "Private video"
                    || video_id.is_none();
                let title = clean_snippet_text(raw_title);
                let channel = clean_snippet_text(
                    item["snippet"]["videoOwnerChannelTitle"]
                        .as_str()
                        .unwrap_or_default(),
                );
                let thumbnail_url = if unavailable {
                    None
                } else {
                    extract_thumbnail(&item["snippet"])
                };
                let (track_ref, track_id, availability) = if unavailable {
                    (
                        self.mint_unavailable_ref(generation),
                        None,
                        TrackAvailability::Unavailable,
                    )
                } else {
                    let vid = video_id.unwrap_or_default();
                    (
                        self.mint_track_ref(generation, vid),
                        Some(stable_track_id(vid)),
                        TrackAvailability::Candidate,
                    )
                };
                TrackItem {
                    track_ref,
                    track_id,
                    title,
                    channel,
                    availability,
                    thumbnail_url,
                }
            })
            .collect();
        let next = self.mint_next_cursor(
            generation,
            &json,
            CursorKind::PlaylistTracks { playlist_id },
        );
        Ok(Page { items, next })
    }

    pub fn liked_videos<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        cursor: Option<&str>,
        max_results: u8,
        now: Instant,
    ) -> Result<Page<TrackItem>, ApiError> {
        let (generation, bearer) = self.authorize(session, now)?;
        let page_token = match cursor {
            Some(reference) => {
                let entry = self.take_cursor(reference, generation)?;
                match entry.kind {
                    CursorKind::LikedVideos => Some(entry.page_token),
                    _ => return Err(ApiError::Invalid),
                }
            }
            None => None,
        };
        let url =
            crate::youtube_library::build_liked_videos_url(max_results, page_token.as_deref())
                .ok_or(ApiError::Invalid)?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let items = json["items"]
            .as_array()
            .ok_or(ApiError::Internal)?
            .iter()
            .map(|item| {
                let video_id = item["id"].as_str().filter(|id| valid_resource_id(id));
                let raw_title = item["snippet"]["title"].as_str().unwrap_or_default();
                let unavailable = raw_title == "Deleted video"
                    || raw_title == "Private video"
                    || video_id.is_none();
                let title = clean_snippet_text(raw_title);
                let channel = clean_snippet_text(
                    item["snippet"]["channelTitle"].as_str().unwrap_or_default(),
                );
                let thumbnail_url = if unavailable {
                    None
                } else {
                    extract_thumbnail(&item["snippet"])
                };
                let (track_ref, track_id, availability) = if unavailable {
                    (
                        self.mint_unavailable_ref(generation),
                        None,
                        TrackAvailability::Unavailable,
                    )
                } else {
                    let vid = video_id.unwrap_or_default();
                    (
                        self.mint_track_ref(generation, vid),
                        Some(stable_track_id(vid)),
                        TrackAvailability::Candidate,
                    )
                };
                TrackItem {
                    track_ref,
                    track_id,
                    title,
                    channel,
                    availability,
                    thumbnail_url,
                }
            })
            .collect();
        let next = self.mint_next_cursor(generation, &json, CursorKind::LikedVideos);
        Ok(Page { items, next })
    }

    pub fn subscriptions<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        cursor: Option<&str>,
        max_results: u8,
        now: Instant,
    ) -> Result<Page<ChannelItem>, ApiError> {
        let (generation, bearer) = self.authorize(session, now)?;
        let page_token = match cursor {
            Some(reference) => {
                let entry = self.take_cursor(reference, generation)?;
                match entry.kind {
                    CursorKind::Subscriptions => Some(entry.page_token),
                    _ => return Err(ApiError::Invalid),
                }
            }
            None => None,
        };
        let url =
            crate::youtube_library::build_subscriptions_url(max_results, page_token.as_deref())
                .ok_or(ApiError::Invalid)?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let items = json["items"]
            .as_array()
            .ok_or(ApiError::Internal)?
            .iter()
            .filter_map(|item| {
                let channel_id = item["snippet"]["resourceId"]["channelId"]
                    .as_str()
                    .filter(|id| valid_resource_id(id))?;
                let title =
                    clean_snippet_text(item["snippet"]["title"].as_str().unwrap_or_default());
                let thumbnail_url = extract_thumbnail(&item["snippet"]);
                Some(ChannelItem {
                    channel_ref: self.mint_playlist_ref(generation, channel_id),
                    title,
                    thumbnail_url,
                })
            })
            .collect();
        let next = self.mint_next_cursor(generation, &json, CursorKind::Subscriptions);
        Ok(Page { items, next })
    }

    pub fn music_trends<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        region_code: &str,
        max_results: u8,
        now: Instant,
    ) -> Result<Page<TrackItem>, ApiError> {
        let (generation, bearer) = self.authorize(session, now)?;
        let url = crate::youtube_library::build_music_trends_url(region_code, max_results)
            .ok_or(ApiError::Invalid)?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let items = json["items"]
            .as_array()
            .ok_or(ApiError::Internal)?
            .iter()
            .map(|item| {
                let video_id = item["id"].as_str().filter(|id| valid_resource_id(id));
                let title =
                    clean_snippet_text(item["snippet"]["title"].as_str().unwrap_or_default());
                let channel = clean_snippet_text(
                    item["snippet"]["channelTitle"].as_str().unwrap_or_default(),
                );
                let thumbnail_url = extract_thumbnail(&item["snippet"]);
                let (track_ref, track_id, availability) = match video_id {
                    Some(vid) => (
                        self.mint_track_ref(generation, vid),
                        Some(stable_track_id(vid)),
                        TrackAvailability::Candidate,
                    ),
                    None => (
                        self.mint_unavailable_ref(generation),
                        None,
                        TrackAvailability::Unavailable,
                    ),
                };
                TrackItem {
                    track_ref,
                    track_id,
                    title,
                    channel,
                    availability,
                    thumbnail_url,
                }
            })
            .collect();
        Ok(Page { items, next: None })
    }

    pub fn track_rating<T: HttpTransport>(
        &mut self,
        session: &mut impl ApiSession,
        transport: &T,
        track_ref: &str,
        now: Instant,
    ) -> Result<crate::youtube_ratings::VideoRating, ApiError> {
        let (generation, bearer) = self.authorize(session, now)?;
        let video_id = self.resolve_track_id(generation, track_ref)?.to_owned();
        let url =
            crate::youtube_ratings::build_get_rating_url(&[&video_id]).ok_or(ApiError::Invalid)?;
        let response = transport.get(&url, &bearer)?;
        session.validate_generation(generation)?;
        let json = parse_ok_json(response)?;
        let raw_items = json["items"].as_array().ok_or(ApiError::Internal)?;
        for item in raw_items {
            if item["videoId"].as_str() == Some(video_id.as_str()) {
                return Ok(match item["rating"].as_str() {
                    Some("like") => crate::youtube_ratings::VideoRating::Like,
                    Some("dislike") => crate::youtube_ratings::VideoRating::Dislike,
                    Some("none") => crate::youtube_ratings::VideoRating::None,
                    _ => crate::youtube_ratings::VideoRating::Unknown,
                });
            }
        }
        Ok(crate::youtube_ratings::VideoRating::Unknown)
    }

    fn authorize(
        &mut self,
        session: &mut impl ApiSession,
        now: Instant,
    ) -> Result<(u64, String), ApiError> {
        let (generation, bearer) = session.authorize(now)?;
        if self.cached_generation != generation {
            self.purge();
            self.cached_generation = generation;
        }
        Ok((generation, bearer))
    }

    fn next_ref(&mut self, prefix: &str) -> String {
        self.next_id = self.next_id.wrapping_add(1);
        format!("{prefix}_{}_{}", self.cached_generation, self.next_id)
    }

    fn mint_track_ref(&mut self, generation: u64, video_id: &str) -> String {
        let reference = self.next_ref("trk");
        self.track_refs.insert(
            reference.clone(),
            RefEntry {
                generation,
                id: video_id.to_owned(),
            },
        );
        reference
    }

    fn mint_unavailable_ref(&mut self, generation: u64) -> String {
        let reference = self.next_ref("una");
        self.track_refs.insert(
            reference.clone(),
            RefEntry {
                generation,
                id: String::new(),
            },
        );
        reference
    }

    fn mint_playlist_ref(&mut self, generation: u64, playlist_id: &str) -> String {
        let reference = self.next_ref("pl");
        self.playlist_refs.insert(
            reference.clone(),
            RefEntry {
                generation,
                id: playlist_id.to_owned(),
            },
        );
        reference
    }

    fn mint_next_cursor(
        &mut self,
        generation: u64,
        json: &Value,
        kind: CursorKind,
    ) -> Option<String> {
        let token = json["nextPageToken"]
            .as_str()
            .filter(|value| !value.is_empty() && value.len() <= MAX_REF_CHARS)?;
        let reference = self.next_ref("cur");
        self.cursors.insert(
            reference.clone(),
            CursorEntry {
                generation,
                kind,
                page_token: token.to_owned(),
            },
        );
        Some(reference)
    }

    fn take_cursor(&self, reference: &str, generation: u64) -> Result<CursorEntry, ApiError> {
        if !valid_opaque_ref(reference) {
            return Err(ApiError::Invalid);
        }
        let entry = self.cursors.get(reference).ok_or(ApiError::Invalid)?;
        if entry.generation != generation {
            return Err(ApiError::SignedOut);
        }
        Ok(entry.clone())
    }
}

fn base_url(endpoint: &str) -> Result<Url, ApiError> {
    let url =
        Url::parse(&format!("{YOUTUBE_API_BASE}/{endpoint}")).map_err(|_| ApiError::Internal)?;
    if url.scheme() != "https" {
        return Err(ApiError::Internal);
    }
    Ok(url)
}

fn parse_ok_json(response: HttpResponse) -> Result<Value, ApiError> {
    match response.status {
        200..=299 => serde_json::from_str(&response.body).map_err(|_| ApiError::Internal),
        401 => Err(ApiError::SignedOut),
        403 => {
            if is_quota_error(&response.body) {
                Err(ApiError::Quota)
            } else {
                Err(ApiError::Unavailable)
            }
        }
        404 => Err(ApiError::Unavailable),
        429 => Err(ApiError::Quota),
        400 => Err(ApiError::Invalid),
        _ => Err(ApiError::Internal),
    }
}

fn is_quota_error(body: &str) -> bool {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    json["error"]["errors"].as_array().is_some_and(|errors| {
        errors.iter().any(|entry| {
            matches!(
                entry["reason"].as_str(),
                Some("quotaExceeded" | "dailyLimitExceeded" | "rateLimitExceeded")
            )
        })
    })
}

fn validate_page_token(token: &str) -> Result<&str, ApiError> {
    if token.is_empty()
        || token.len() > MAX_REF_CHARS
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'='))
    {
        return Err(ApiError::Invalid);
    }
    Ok(token)
}

fn valid_resource_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_REF_CHARS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn valid_opaque_ref(reference: &str) -> bool {
    !reference.is_empty()
        && reference.len() <= MAX_REF_CHARS
        && reference.bytes().all(|byte| byte.is_ascii_graphic())
}

fn extract_thumbnail(snippet: &Value) -> Option<String> {
    let thumbs = &snippet["thumbnails"];
    for key in ["medium", "high", "default"] {
        if let Some(raw) = thumbs[key]["url"].as_str() {
            if let Ok(url) = Url::parse(raw) {
                if crate::https::is_allowed_thumbnail_url(&url) {
                    return Some(url.to_string());
                }
            }
        }
    }
    None
}

fn clean_snippet_text(text: &str) -> String {
    truncate_chars(&decode_html_entities(text))
}

/// Decodes common HTML character entities returned by YouTube Data API v3 snippets
/// (e.g. `&quot;`, `&#39;`, `&amp;`).
pub fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        let Some(semi) = after_amp.find(';') else {
            out.push_str(&rest[amp..]);
            return out;
        };
        if semi > 10 {
            out.push('&');
            rest = after_amp;
            continue;
        }
        let entity = &after_amp[..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some(' '),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &after_amp[semi + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

fn truncate_chars(text: &str) -> String {
    text.chars().take(MAX_TEXT_CHARS).collect()
}

#[cfg(test)]
#[test]
fn decodes_youtube_html_entities() {
    assert_eq!(
        decode_html_entities("Sufjan Stevens &quot;Futile Devices&quot; &#39;Live&#39; &amp; More"),
        "Sufjan Stevens \"Futile Devices\" 'Live' & More"
    );
    assert_eq!(
        decode_html_entities("A &lt;B&gt; &#x27;C&#x27;"),
        "A <B> 'C'"
    );
    assert_eq!(decode_html_entities("Plain & unknown"), "Plain & unknown");
}

#[cfg(test)]
#[test]
fn stable_track_id_is_deterministic_and_opaque() {
    let raw_id = "dQw4w9WgXcQ";
    let first = stable_track_id(raw_id);
    let second = stable_track_id(raw_id);
    let other = stable_track_id("9bZkp7q19f0");
    assert_eq!(first, second);
    assert_ne!(first, other);
    assert!(first.starts_with("yt_"));
    assert_eq!(first.len(), 35);
    assert!(!first.contains(raw_id));
}
