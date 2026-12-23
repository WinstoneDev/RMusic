use crate::{
    api::{
        ApiError, HttpTransport, Page, PlaylistItem, TrackAvailability, TrackItem, YoutubeClient,
        MAX_QUERY_CHARS, MAX_REF_CHARS,
    },
    auth::SessionStore,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Instant,
};

pub const STUDIO_WINDOW_LABEL: &str = "studio";
pub const DEFAULT_PAGE_SIZE: u8 = 25;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatusResponse {
    pub status: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDto {
    pub track_ref: String,
    pub title: String,
    pub channel: String,
    pub availability: &'static str,
}

impl From<TrackItem> for TrackDto {
    fn from(item: TrackItem) -> Self {
        Self {
            track_ref: item.track_ref,
            title: item.title,
            channel: item.channel,
            availability: match item.availability {
                TrackAvailability::Candidate => "candidate",
                TrackAvailability::Unavailable => "unavailable",
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDto {
    pub playlist_ref: String,
    pub title: String,
}

impl From<PlaylistItem> for PlaylistDto {
    fn from(item: PlaylistItem) -> Self {
        Self {
            playlist_ref: item.playlist_ref,
            title: item.title,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PageDto<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

impl<T, U: From<T>> From<Page<T>> for PageDto<U> {
    fn from(page: Page<T>) -> Self {
        Self {
            items: page.items.into_iter().map(U::from).collect(),
            next: page.next,
        }
    }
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

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaylistsInput {
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TracksInput {
    pub playlist_ref: String,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SelectInput {
    pub track_ref: String,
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

/// In-memory state backing the 7 closed studio commands.
/// Never persists tokens or exposes raw URLs / IDs over IPC.
#[derive(Default)]
pub struct StudioState {
    session: Mutex<SessionStore>,
    client: Mutex<YoutubeClient>,
    player_open: AtomicBool,
}

impl StudioState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_session(session: SessionStore) -> Self {
        Self {
            session: Mutex::new(session),
            client: Mutex::new(YoutubeClient::new()),
            player_open: AtomicBool::new(false),
        }
    }

    pub fn is_player_open(&self) -> bool {
        self.player_open.load(Ordering::Acquire)
    }

    pub fn connect(&self) -> Result<StatusResponse, &'static str> {
        let session = self
            .session
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        if session.generation() == 0 {
            return Err(ApiError::SignedOut.as_code());
        }
        Ok(StatusResponse {
            status: "connected",
        })
    }

    pub fn disconnect(&self) -> Result<StatusResponse, &'static str> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        session.clear();
        drop(session);
        let mut client = self
            .client
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        client.purge();
        self.player_open.store(false, Ordering::Release);
        Ok(StatusResponse {
            status: "disconnected",
        })
    }

    pub fn search<T: HttpTransport>(
        &self,
        transport: &T,
        input: SearchInput,
        now: Instant,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        let query = input.query.trim();
        if query.is_empty() || query.chars().count() > MAX_QUERY_CHARS {
            return Err(ApiError::Invalid.as_code());
        }
        validate_optional_ref(input.cursor.as_deref())?;
        let mut session = self
            .session
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        let mut client = self
            .client
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        client
            .search(
                &mut session,
                transport,
                query,
                input.cursor.as_deref(),
                DEFAULT_PAGE_SIZE,
                now,
            )
            .map(PageDto::from)
            .map_err(ApiError::as_code)
    }

    pub fn playlists<T: HttpTransport>(
        &self,
        transport: &T,
        input: PlaylistsInput,
        now: Instant,
    ) -> Result<PageDto<PlaylistDto>, &'static str> {
        validate_optional_ref(input.cursor.as_deref())?;
        let mut session = self
            .session
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        let mut client = self
            .client
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        client
            .playlists(
                &mut session,
                transport,
                input.cursor.as_deref(),
                DEFAULT_PAGE_SIZE,
                now,
            )
            .map(PageDto::from)
            .map_err(ApiError::as_code)
    }

    pub fn tracks<T: HttpTransport>(
        &self,
        transport: &T,
        input: TracksInput,
        now: Instant,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        validate_ref(&input.playlist_ref)?;
        validate_optional_ref(input.cursor.as_deref())?;
        let mut session = self
            .session
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        let mut client = self
            .client
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        client
            .playlist_tracks(
                &mut session,
                transport,
                &input.playlist_ref,
                input.cursor.as_deref(),
                DEFAULT_PAGE_SIZE,
                now,
            )
            .map(PageDto::from)
            .map_err(ApiError::as_code)
    }

    pub fn select(&self, input: SelectInput, now: Instant) -> Result<StatusResponse, &'static str> {
        validate_ref(&input.track_ref)?;
        let mut session = self
            .session
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        let _token = session
            .active_token(now)
            .map_err(|error| ApiError::from(error).as_code())?;
        let generation = session.generation();
        drop(session);
        let client = self
            .client
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        let _video_id = client
            .resolve_track_id(generation, &input.track_ref)
            .map_err(ApiError::as_code)?;
        self.player_open.store(true, Ordering::Release);
        Ok(StatusResponse { status: "opened" })
    }

    pub fn close_player(&self) -> Result<StatusResponse, &'static str> {
        self.player_open.store(false, Ordering::Release);
        Ok(StatusResponse { status: "closed" })
    }
}

/// Placeholder transport until an approved HTTPS client is wired.
/// Always fails closed with `offline` instead of making unverified calls.
struct UnconfiguredTransport;

impl HttpTransport for UnconfiguredTransport {
    fn get(
        &self,
        _url: &url::Url,
        _bearer_header: &str,
    ) -> Result<crate::api::HttpResponse, ApiError> {
        Err(ApiError::Offline)
    }
}

fn validate_tauri_caller(
    webview: &tauri::Webview,
    request: &tauri::ipc::Request<'_>,
) -> Result<(), &'static str> {
    let url = webview.url().map_err(|_| ApiError::Invalid.as_code())?;
    let host = url.host_str().ok_or_else(|| ApiError::Invalid.as_code())?;
    let page_origin = match url.port() {
        Some(port) => format!("{}://{host}:{port}", url.scheme()),
        None => format!("{}://{host}", url.scheme()),
    };
    validate_caller(webview.label(), true, &page_origin)?;

    if let Some(header) = request.headers().get("origin") {
        let origin_str = header.to_str().map_err(|_| ApiError::Invalid.as_code())?;
        validate_caller(webview.label(), true, origin_str)?;
    }
    Ok(())
}

fn parse_request_body<T: serde::de::DeserializeOwned>(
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
pub fn connect(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    state.connect()
}

#[tauri::command]
pub fn disconnect(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    state.disconnect()
}

#[tauri::command]
pub fn search(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<TrackDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: SearchInput = parse_request_body(&request)?;
    state.search(&UnconfiguredTransport, input, Instant::now())
}

#[tauri::command]
pub fn playlists(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<PlaylistDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: PlaylistsInput = parse_request_body(&request)?;
    state.playlists(&UnconfiguredTransport, input, Instant::now())
}

#[tauri::command]
pub fn tracks(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<TrackDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: TracksInput = parse_request_body(&request)?;
    state.tracks(&UnconfiguredTransport, input, Instant::now())
}

#[tauri::command]
pub fn select(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: SelectInput = parse_request_body(&request)?;
    state.select(input, Instant::now())
}

#[tauri::command]
pub fn close_player(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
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

fn validate_optional_ref(reference: Option<&str>) -> Result<(), &'static str> {
    match reference {
        Some(value) => validate_ref(value),
        None => Ok(()),
    }
}
