use crate::{
    api::{stable_track_id, ApiError, MAX_QUERY_CHARS, MAX_REF_CHARS},
    catalog::{Catalog, CatalogClient, CatalogTrack},
    https::ThumbnailFetcher,
    player::PlayerBounds,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

pub const STUDIO_WINDOW_LABEL: &str = "studio";
const MAX_THUMBNAIL_CACHE: usize = 250;
const MAX_CURSORS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatusResponse {
    pub status: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDto {
    pub track_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<String>,
    pub title: String,
    pub channel: String,
    pub availability: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TrendsInput {
    pub region_code: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PageDto<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyInput {}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    pub query: String,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundsInput {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl BoundsInput {
    pub fn validated(self) -> Option<PlayerBounds> {
        PlayerBounds::validated(self.x, self.y, self.width, self.height)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SelectInput {
    pub track_ref: String,
    #[serde(default)]
    pub bounds: Option<BoundsInput>,
}

/// Validates that an IPC call comes exclusively from the main frame of the
/// local `studio` window (never from `player`, J0, subframes, or remote hosts).
pub fn validate_caller(
    window_label: &str,
    is_main_frame: bool,
    origin: &str,
) -> Result<(), &'static str> {
    if window_label != STUDIO_WINDOW_LABEL || !is_main_frame {
        return Err(ApiError::Invalid.as_code());
    }
    let allowed_origin = matches!(origin, "http://tauri.localhost" | "tauri://localhost");
    if !allowed_origin {
        return Err(ApiError::Invalid.as_code());
    }
    Ok(())
}

/// État en mémoire des commandes du Studio. L'interface ne reçoit que des
/// références opaques ; les identifiants et curseurs réels restent ici.
#[derive(Clone, Default)]
pub struct StudioState {
    data: Arc<Mutex<StudioData>>,
}

#[derive(Default)]
struct StudioData {
    videos: HashMap<String, String>,
    cursors: HashMap<String, Cursor>,
    cursor_seq: u64,
    thumb_cache: HashMap<String, String>,
    player_open: bool,
}

#[derive(Clone)]
struct Cursor {
    query: String,
    continuation: String,
}

impl StudioState {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> Result<MutexGuard<'_, StudioData>, &'static str> {
        self.data.lock().map_err(|_| ApiError::Internal.as_code())
    }

    pub fn is_player_open(&self) -> bool {
        self.lock().is_ok_and(|data| data.player_open)
    }

    /// Enregistre les titres reçus et renvoie leur version affichable, suivie de
    /// l'adresse de leur pochette (jamais transmise à l'interface).
    fn register(
        &self,
        tracks: Vec<CatalogTrack>,
    ) -> Result<(Vec<TrackDto>, Vec<Option<String>>), &'static str> {
        let mut data = self.lock()?;
        Ok(tracks
            .into_iter()
            .map(|track| {
                let track_ref = stable_track_id(&track.video_id);
                data.videos.insert(track_ref.clone(), track.video_id);
                let dto = TrackDto {
                    track_id: Some(track_ref.clone()),
                    track_ref,
                    title: track.title,
                    channel: track.artist,
                    availability: if track.available {
                        "candidate"
                    } else {
                        "unavailable"
                    },
                    thumbnail: None,
                };
                (dto, track.thumbnail_url)
            })
            .unzip())
    }

    /// Bloquant : à appeler hors du fil principal.
    pub fn search(
        &self,
        catalog: &impl Catalog,
        input: SearchInput,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        let (mut page, thumbnails) = self.search_text(catalog, input)?;
        self.attach_thumbnails(&mut page.items, thumbnails);
        Ok(page)
    }

    fn search_text(
        &self,
        catalog: &impl Catalog,
        input: SearchInput,
    ) -> Result<(PageDto<TrackDto>, Vec<Option<String>>), &'static str> {
        let query = input.query.trim();
        if query.is_empty() || query.chars().count() > MAX_QUERY_CHARS {
            return Err(ApiError::Invalid.as_code());
        }
        let cursor = match input.cursor.as_deref() {
            Some(reference) => {
                validate_ref(reference)?;
                let cursor = self.lock()?.cursors.get(reference).cloned();
                Some(
                    cursor
                        .filter(|cursor| cursor.query == query)
                        .ok_or(ApiError::Invalid.as_code())?,
                )
            }
            None => None,
        };
        let page = catalog
            .search(
                query,
                cursor.as_ref().map(|cursor| cursor.continuation.as_str()),
            )
            .map_err(ApiError::as_code)?;
        let (items, thumbnails) = self.register(page.tracks)?;
        let next = match page.continuation {
            Some(continuation) if !items.is_empty() => {
                let mut data = self.lock()?;
                if data.cursors.len() >= MAX_CURSORS {
                    data.cursors.clear();
                }
                data.cursor_seq += 1;
                let reference = format!("cur_{}", data.cursor_seq);
                data.cursors.insert(
                    reference.clone(),
                    Cursor {
                        query: query.to_owned(),
                        continuation,
                    },
                );
                Some(reference)
            }
            _ => None,
        };
        Ok((PageDto { items, next }, thumbnails))
    }

    /// Bloquant : à appeler hors du fil principal.
    pub fn music_trends(
        &self,
        catalog: &impl Catalog,
        input: TrendsInput,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        let region = input.region_code.trim().to_ascii_uppercase();
        if region.len() != 2 || !region.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(ApiError::Invalid.as_code());
        }
        let tracks = catalog.trends(&region).map_err(ApiError::as_code)?;
        let (mut items, thumbnails) = self.register(tracks)?;
        self.attach_thumbnails(&mut items, thumbnails);
        Ok(PageDto { items, next: None })
    }

    fn attach_thumbnails(&self, items: &mut [TrackDto], urls: Vec<Option<String>>) {
        let mut missing = Vec::new();
        if let Ok(data) = self.lock() {
            for url in urls.iter().flatten() {
                if !data.thumb_cache.contains_key(url) && !missing.contains(url) {
                    missing.push(url.clone());
                }
            }
        }
        let fetched = if missing.is_empty() {
            Vec::new()
        } else {
            ThumbnailFetcher::new()
                .map(|fetcher| fetcher.fetch_batch(&missing))
                .unwrap_or_default()
        };
        let Ok(mut data) = self.lock() else {
            return;
        };
        for (item, url) in items.iter_mut().zip(&urls) {
            let Some(url) = url else { continue };
            item.thumbnail = data.thumb_cache.get(url).cloned().or_else(|| {
                fetched
                    .iter()
                    .find(|(known, _)| known == url)
                    .map(|(_, image)| image.clone())
            });
        }
        if data.thumb_cache.len() + fetched.len() > MAX_THUMBNAIL_CACHE {
            data.thumb_cache.clear();
        }
        data.thumb_cache.extend(fetched);
    }

    /// Une référence d'une session précédente est inconnue : elle est signalée
    /// indisponible, jamais remplacée par un autre titre.
    pub fn resolve_track_video(&self, track_ref: &str) -> Result<String, &'static str> {
        validate_ref(track_ref)?;
        self.lock()?
            .videos
            .get(track_ref)
            .cloned()
            .ok_or(ApiError::Unavailable.as_code())
    }

    pub fn resolve_official_watch_url(&self, track_ref: &str) -> Result<url::Url, &'static str> {
        let video_id = self.resolve_track_video(track_ref)?;
        let raw = url::Url::parse(&format!("https://www.youtube.com/watch?v={video_id}"))
            .map_err(|_| ApiError::Invalid.as_code())?;
        crate::player::official_link(&raw).ok_or(ApiError::Invalid.as_code())
    }

    pub(crate) fn set_player_open(&self, open: bool) -> Result<(), &'static str> {
        self.lock()?.player_open = open;
        Ok(())
    }

    pub fn close_player(&self) -> Result<StatusResponse, &'static str> {
        self.set_player_open(false)?;
        Ok(StatusResponse { status: "closed" })
    }
}

pub(crate) fn validate_tauri_caller(
    webview: &tauri::Webview,
    request: &tauri::ipc::Request<'_>,
) -> Result<(), &'static str> {
    let url = webview.url().map_err(|_| ApiError::Invalid.as_code())?;
    if !crate::window::is_allowed_studio_url(&url) {
        return Err(ApiError::Invalid.as_code());
    }
    let host = url.host_str().ok_or_else(|| ApiError::Invalid.as_code())?;
    let page_origin = match url.port() {
        Some(port) => format!("{}://{host}:{port}", url.scheme()),
        None => format!("{}://{host}", url.scheme()),
    };
    // Isolation is enforced at three real shell layers on `studio`:
    // 1. `capabilities: ["studio"]` grants these commands exclusively to `studio` (never `player`).
    // 2. Strict CSP (`frame-src 'none'; frame-ancestors 'none'; object-src 'none'`) forbids subframes.
    // 3. `on_navigation` (`is_allowed_studio_url`) pins `studio` to local `studio.html`.
    validate_caller(webview.label(), true, &page_origin)?;

    if let Some(header) = request.headers().get("origin") {
        let origin_str = header.to_str().map_err(|_| ApiError::Invalid.as_code())?;
        validate_caller(webview.label(), true, origin_str)?;
    }
    Ok(())
}

pub(crate) fn parse_request_body<T: serde::de::DeserializeOwned>(
    request: &tauri::ipc::Request<'_>,
) -> Result<T, &'static str> {
    match request.body() {
        tauri::ipc::InvokeBody::Json(value) => {
            serde_json::from_value(value.clone()).map_err(|_| ApiError::Invalid.as_code())
        }
        tauri::ipc::InvokeBody::Raw(_) => Err(ApiError::Invalid.as_code()),
    }
}

#[tauri::command]
pub async fn search(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<TrackDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: SearchInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = CatalogClient::new().map_err(ApiError::as_code)?;
        state.search(&catalog, input)
    })
    .await
    .map_err(|_| ApiError::Internal.as_code())?
}

#[tauri::command]
pub async fn select(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
    audio: tauri::State<'_, crate::local_commands::LocalAudioState>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: SelectInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    let audio = audio.inner().clone();
    let video_id = state.resolve_track_video(&input.track_ref)?;
    ytm.pause_if_open(&app);
    tauri::async_runtime::spawn_blocking(move || {
        audio.play_youtube(&input.track_ref, &video_id, 0)?;
        state.set_player_open(true)?;
        Ok(StatusResponse { status: "opened" })
    })
    .await
    .map_err(|_| ApiError::Internal.as_code())?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OfficialLinkInput {
    pub track_ref: String,
}

#[tauri::command]
pub fn open_official_link(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: OfficialLinkInput = parse_request_body(&request)?;
    let url = state.resolve_official_watch_url(&input.track_ref)?;
    crate::platform::open_system_browser(&url).map_err(|_| ApiError::Unavailable.as_code())?;
    Ok(StatusResponse { status: "opened" })
}

#[tauri::command]
pub async fn ytm_open_login(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    ytm.open_login(&app)?;
    Ok(StatusResponse { status: "opened" })
}

#[tauri::command]
pub fn ytm_hide_window(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    ytm.hide_window(&app);
    Ok(StatusResponse { status: "hidden" })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AudioQualityInput {
    pub audio_quality: String,
}

#[tauri::command]
pub fn ytm_status(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<crate::ytm_session::YtmStatusDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    Ok(ytm.status(&app))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtistMetadataInput {
    name: String,
}

#[tauri::command]
pub async fn metadata_artist(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    meta: tauri::State<'_, Option<crate::metadata::TheAudioDbClient>>,
) -> Result<Option<crate::metadata::StudioArtistMetadata>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: ArtistMetadataInput = parse_request_body(&request)?;
    let trimmed = input.name.trim().to_owned();
    if trimmed.len() < 2 || trimmed.chars().count() > 160 {
        return Err(ApiError::Invalid.as_code());
    }
    let Some(client) = meta.inner().clone() else {
        return Ok(None);
    };
    let result =
        tauri::async_runtime::spawn_blocking(move || client.lookup_artist_for_ui(&trimmed))
            .await
            .map_err(|_| ApiError::Internal.as_code())?;
    Ok(result)
}

#[tauri::command]
pub async fn music_trends(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<TrackDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: TrendsInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = CatalogClient::new().map_err(ApiError::as_code)?;
        state.music_trends(&catalog, input)
    })
    .await
    .map_err(|_| ApiError::Internal.as_code())?
}

#[tauri::command]
pub fn ytm_get_settings(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<crate::ytm_session::YtmSettingsDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    Ok(ytm.get_settings(&app))
}

#[tauri::command]
pub fn ytm_set_audio_quality(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<crate::ytm_session::YtmSettingsDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: AudioQualityInput = parse_request_body(&request)?;
    let quality = crate::ytm::AudioQuality::parse(&input.audio_quality)
        .ok_or_else(|| ApiError::Invalid.as_code())?;
    Ok(ytm.set_audio_quality(&app, quality))
}

#[tauri::command]
pub fn resize_player(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
) -> Result<StatusResponse, &'static str> {
    use tauri::Manager;

    validate_tauri_caller(&webview, &request)?;
    let input: BoundsInput = parse_request_body(&request)?;
    let bounds = input
        .validated()
        .ok_or_else(|| ApiError::Invalid.as_code())?;
    let studio = app
        .get_webview_window(STUDIO_WINDOW_LABEL)
        .ok_or_else(|| ApiError::Invalid.as_code())?;
    let _ = crate::player::reposition_studio_player(&app, &studio, bounds);
    Ok(StatusResponse { status: "resized" })
}

#[tauri::command]
pub fn close_player(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
    audio: tauri::State<'_, crate::local_commands::LocalAudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    audio.stop_youtube();
    crate::player::close_studio_player(&app);
    ytm.pause_if_open(&app);
    state.close_player()
}

fn validate_ref(reference: &str) -> Result<(), &'static str> {
    if reference.is_empty()
        || reference.len() > MAX_REF_CHARS
        || !reference.bytes().all(|byte| byte.is_ascii_graphic())
        || reference.contains("://")
    {
        return Err(ApiError::Invalid.as_code());
    }
    Ok(())
}
