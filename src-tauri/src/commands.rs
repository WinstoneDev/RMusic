use crate::{
    api::{
        ApiError, ApiSession, HttpTransport, Page, PlaylistItem, TrackAvailability, TrackItem,
        YoutubeClient, MAX_QUERY_CHARS, MAX_REF_CHARS,
    },
    auth::{AccessToken, AuthError, SessionStore},
    https::YoutubeHttpsTransport,
    oauth::{self, DesktopCredentials},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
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

/// In-memory state backing the seven closed Studio commands.
#[derive(Clone, Default)]
pub struct StudioState {
    data: Arc<Mutex<StudioData>>,
    catalog_gate: Arc<Mutex<()>>,
    player_gate: Arc<Mutex<()>>,
}

#[derive(Default)]
struct StudioData {
    session: SessionStore,
    client: YoutubeClient,
    pending: Option<Arc<AtomicBool>>,
    player_open: bool,
    closed: bool,
}

impl StudioData {
    fn clear(&mut self) {
        if let Some(cancel) = self.pending.take() {
            cancel.store(true, Ordering::Release);
        }
        self.session.clear();
        self.client.purge();
        self.player_open = false;
    }

    fn generation(&mut self, now: Instant) -> Result<u64, ApiError> {
        match self.session.active_token(now) {
            Ok(_) => Ok(self.session.generation()),
            Err(AuthError::Expired) => {
                self.client.purge();
                self.player_open = false;
                Err(ApiError::SignedOut)
            }
            Err(error) => Err(error.into()),
        }
    }

    fn validate_generation(&mut self, expected: u64, now: Instant) -> Result<(), ApiError> {
        self.generation(now).and_then(|current| {
            if current == expected {
                Ok(())
            } else {
                Err(ApiError::Canceled)
            }
        })
    }
}

/// A worker can obtain a bearer header and verify its session without
/// holding the session lock while it waits on the network.
struct CatalogSession<'a> {
    state: &'a StudioState,
    generation: u64,
    now: Instant,
}

impl ApiSession for CatalogSession<'_> {
    fn authorize(&mut self, now: Instant) -> Result<(u64, String), ApiError> {
        let mut data = self.state.lock()?;
        data.validate_generation(self.generation, now)?;
        data.session.authorize(now)
    }

    fn validate_generation(&mut self, generation: u64) -> Result<(), ApiError> {
        self.state
            .lock()?
            .validate_generation(generation, self.now.max(Instant::now()))
    }
}

impl StudioState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_session(session: SessionStore) -> Self {
        Self {
            data: Arc::new(Mutex::new(StudioData {
                session,
                ..StudioData::default()
            })),
            ..Self::default()
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, StudioData>, ApiError> {
        self.data.lock().map_err(|_| ApiError::Internal)
    }

    pub fn is_player_open(&self) -> bool {
        self.lock().is_ok_and(|data| data.player_open)
    }

    pub fn connect(&self) -> Result<StatusResponse, &'static str> {
        self.generation(Instant::now())?;
        Ok(StatusResponse {
            status: "connected",
        })
    }

    fn begin_login(&self) -> Result<Arc<AtomicBool>, ApiError> {
        let mut data = self.lock()?;
        if data.closed || data.pending.is_some() {
            return Err(ApiError::Canceled);
        }
        data.clear();
        let cancel = Arc::new(AtomicBool::new(false));
        data.pending = Some(cancel.clone());
        Ok(cancel)
    }

    fn finish_login(
        &self,
        attempt: &Arc<AtomicBool>,
        result: Result<AccessToken, AuthError>,
    ) -> Result<StatusResponse, ApiError> {
        let mut data = self.lock()?;
        if data.closed
            || !data
                .pending
                .as_ref()
                .is_some_and(|pending| Arc::ptr_eq(pending, attempt))
        {
            return Err(ApiError::Canceled);
        }
        data.pending = None;
        let token = result.map_err(|error| match error {
            AuthError::AccessDenied | AuthError::Expired => ApiError::Canceled,
            error => error.into(),
        })?;
        let expires_at = token.expires_at();
        if token.is_expired(Instant::now()) {
            return Err(ApiError::SignedOut);
        }
        let generation = data.session.set_token(token);
        let data = Arc::downgrade(&self.data);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep_until(tokio::time::Instant::from_std(expires_at)).await;
            if let Some(data) = data.upgrade() {
                if let Ok(mut data) = data.lock() {
                    if data.session.is_generation_current(generation) {
                        data.clear();
                    }
                }
            }
        });
        Ok(StatusResponse {
            status: "connected",
        })
    }

    pub fn disconnect(&self) -> Result<StatusResponse, &'static str> {
        self.lock().map_err(ApiError::as_code)?.clear();
        Ok(StatusResponse {
            status: "disconnected",
        })
    }

    /// Cancels any pending OAuth attempt, purges session state, and permanently
    /// prevents new login attempts for this Studio instance.
    pub fn shutdown(&self) -> Result<(), &'static str> {
        let mut data = self.lock().map_err(ApiError::as_code)?;
        data.closed = true;
        data.clear();
        Ok(())
    }

    fn generation(&self, now: Instant) -> Result<u64, &'static str> {
        self.lock()
            .and_then(|mut data| data.generation(now))
            .map_err(ApiError::as_code)
    }

    fn lock_player(&self) -> Result<MutexGuard<'_, ()>, &'static str> {
        self.player_gate
            .lock()
            .map_err(|_| ApiError::Internal.as_code())
    }

    fn is_generation_current(&self, generation: u64, now: Instant) -> bool {
        self.lock()
            .and_then(|mut data| data.generation(now))
            .map(|current| current == generation)
            .unwrap_or(false)
    }

    fn catalog<R>(
        &self,
        generation: u64,
        now: Instant,
        read: impl FnOnce(&mut YoutubeClient, &mut CatalogSession<'_>, Instant) -> Result<R, ApiError>,
    ) -> Result<R, &'static str> {
        let _gate = self
            .catalog_gate
            .lock()
            .map_err(|_| ApiError::Internal.as_code())?;
        let now = now.max(Instant::now());
        let mut client = {
            let mut data = self.lock().map_err(ApiError::as_code)?;
            data.validate_generation(generation, now)
                .map_err(ApiError::as_code)?;
            data.client.clone()
        };
        let mut session = CatalogSession {
            state: self,
            generation,
            now,
        };
        let result = read(&mut client, &mut session, now);
        let mut data = self.lock().map_err(ApiError::as_code)?;
        data.validate_generation(generation, now.max(Instant::now()))
            .map_err(ApiError::as_code)?;
        if matches!(result, Err(ApiError::SignedOut)) {
            data.clear();
        } else {
            data.client = client;
        }
        result.map_err(ApiError::as_code)
    }

    pub fn search<T: HttpTransport>(
        &self,
        transport: &T,
        input: SearchInput,
        now: Instant,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        self.search_at_generation(transport, input, now, self.generation(now)?)
    }

    fn search_at_generation<T: HttpTransport>(
        &self,
        transport: &T,
        input: SearchInput,
        now: Instant,
        generation: u64,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        let query = input.query.trim();
        if query.is_empty() || query.chars().count() > MAX_QUERY_CHARS {
            return Err(ApiError::Invalid.as_code());
        }
        validate_optional_ref(input.cursor.as_deref())?;
        self.catalog(generation, now, |client, session, now| {
            client
                .search(
                    session,
                    transport,
                    query,
                    input.cursor.as_deref(),
                    DEFAULT_PAGE_SIZE,
                    now,
                )
                .map(PageDto::from)
        })
    }

    pub fn playlists<T: HttpTransport>(
        &self,
        transport: &T,
        input: PlaylistsInput,
        now: Instant,
    ) -> Result<PageDto<PlaylistDto>, &'static str> {
        self.playlists_at_generation(transport, input, now, self.generation(now)?)
    }

    fn playlists_at_generation<T: HttpTransport>(
        &self,
        transport: &T,
        input: PlaylistsInput,
        now: Instant,
        generation: u64,
    ) -> Result<PageDto<PlaylistDto>, &'static str> {
        validate_optional_ref(input.cursor.as_deref())?;
        self.catalog(generation, now, |client, session, now| {
            client
                .playlists(
                    session,
                    transport,
                    input.cursor.as_deref(),
                    DEFAULT_PAGE_SIZE,
                    now,
                )
                .map(PageDto::from)
        })
    }

    pub fn tracks<T: HttpTransport>(
        &self,
        transport: &T,
        input: TracksInput,
        now: Instant,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        self.tracks_at_generation(transport, input, now, self.generation(now)?)
    }

    fn tracks_at_generation<T: HttpTransport>(
        &self,
        transport: &T,
        input: TracksInput,
        now: Instant,
        generation: u64,
    ) -> Result<PageDto<TrackDto>, &'static str> {
        validate_ref(&input.playlist_ref)?;
        validate_optional_ref(input.cursor.as_deref())?;
        self.catalog(generation, now, |client, session, now| {
            client
                .playlist_tracks(
                    session,
                    transport,
                    &input.playlist_ref,
                    input.cursor.as_deref(),
                    DEFAULT_PAGE_SIZE,
                    now,
                )
                .map(PageDto::from)
        })
    }

    pub fn select(&self, input: SelectInput, now: Instant) -> Result<StatusResponse, &'static str> {
        let (_generation, _destination) = self.resolve_track_destination(input, now)?;
        self.set_player_open(true)?;
        Ok(StatusResponse { status: "opened" })
    }

    pub(crate) fn resolve_track_destination(
        &self,
        input: SelectInput,
        now: Instant,
    ) -> Result<(u64, url::Url), &'static str> {
        validate_ref(&input.track_ref)?;
        let mut data = self.lock().map_err(ApiError::as_code)?;
        let generation = data.generation(now).map_err(ApiError::as_code)?;
        let video_id = data
            .client
            .resolve_track_id(generation, &input.track_ref)
            .map_err(ApiError::as_code)?;
        let url = crate::player::player_url(video_id).ok_or_else(|| ApiError::Invalid.as_code())?;
        Ok((generation, url))
    }

    pub(crate) fn set_player_open(&self, open: bool) -> Result<(), &'static str> {
        self.lock().map_err(ApiError::as_code)?.player_open = open;
        Ok(())
    }

    pub fn close_player(&self) -> Result<StatusResponse, &'static str> {
        self.set_player_open(false)?;
        Ok(StatusResponse { status: "closed" })
    }
}

fn validate_tauri_caller(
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
pub async fn connect(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    let attempt = state.begin_login().map_err(ApiError::as_code)?;
    let cancel = attempt.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        if cancel.load(Ordering::Acquire) {
            return Err(AuthError::Canceled);
        }
        let credentials = DesktopCredentials::load().ok_or(AuthError::Io)?;
        if cancel.load(Ordering::Acquire) {
            return Err(AuthError::Canceled);
        }
        oauth::authorize(credentials, cancel)
    })
    .await
    .unwrap_or(Err(AuthError::Io));
    state
        .finish_login(&attempt, result)
        .map_err(ApiError::as_code)
}

#[tauri::command]
pub fn disconnect(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    crate::player::close_studio_player(&app);
    state.disconnect()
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
    let generation = state.generation(Instant::now())?;
    tauri::async_runtime::spawn_blocking(move || {
        let transport = YoutubeHttpsTransport::new().map_err(ApiError::as_code)?;
        state.search_at_generation(&transport, input, Instant::now(), generation)
    })
    .await
    .map_err(|_| ApiError::Internal.as_code())?
}

#[tauri::command]
pub async fn playlists(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<PlaylistDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: PlaylistsInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    let generation = state.generation(Instant::now())?;
    tauri::async_runtime::spawn_blocking(move || {
        let transport = YoutubeHttpsTransport::new().map_err(ApiError::as_code)?;
        state.playlists_at_generation(&transport, input, Instant::now(), generation)
    })
    .await
    .map_err(|_| ApiError::Internal.as_code())?
}

#[tauri::command]
pub async fn tracks(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<PageDto<TrackDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: TracksInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    let generation = state.generation(Instant::now())?;
    tauri::async_runtime::spawn_blocking(move || {
        let transport = YoutubeHttpsTransport::new().map_err(ApiError::as_code)?;
        state.tracks_at_generation(&transport, input, Instant::now(), generation)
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
) -> Result<StatusResponse, &'static str> {
    use tauri::Manager;

    validate_tauri_caller(&webview, &request)?;
    let input: SelectInput = parse_request_body(&request)?;
    let state = state.inner().clone();
    let _player_guard = state.lock_player()?;
    let (generation, destination) = state.resolve_track_destination(input, Instant::now())?;
    let studio = app
        .get_webview_window(STUDIO_WINDOW_LABEL)
        .ok_or_else(|| ApiError::Invalid.as_code())?;
    if crate::player::open_studio_player(&app, &studio, destination).is_err() {
        let _ = state.set_player_open(false);
        return Err("player");
    }
    if !state.is_generation_current(generation, Instant::now()) {
        crate::player::close_studio_player(&app);
        let _ = state.set_player_open(false);
        return Err(ApiError::SignedOut.as_code());
    }
    state.set_player_open(true)?;
    Ok(StatusResponse { status: "opened" })
}

#[tauri::command]
pub fn close_player(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, StudioState>,
) -> Result<StatusResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let _input: EmptyInput = parse_request_body(&request)?;
    crate::player::close_studio_player(&app);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::HttpResponse, auth::YOUTUBE_READONLY_SCOPE};
    use std::{sync::mpsc, thread, time::Duration};

    fn token(now: Instant) -> AccessToken {
        let body = format!(
            r#"{{"access_token":"fixture","token_type":"Bearer","expires_in":60,"scope":"{YOUTUBE_READONLY_SCOPE}"}}"#
        );
        AccessToken::from_token_response(&body, now).unwrap()
    }

    #[test]
    fn canceled_login_cannot_install_a_token_or_replace_a_new_attempt() {
        let state = StudioState::new();
        let old_attempt = state.begin_login().unwrap();
        assert_eq!(state.begin_login().unwrap_err(), ApiError::Canceled);
        state.disconnect().unwrap();
        assert!(old_attempt.load(Ordering::Acquire));
        let new_attempt = state.begin_login().unwrap();
        assert_eq!(
            state.finish_login(&old_attempt, Ok(token(Instant::now()))),
            Err(ApiError::Canceled)
        );
        assert_eq!(state.connect(), Err("signed_out"));
        assert_eq!(
            state.finish_login(&new_attempt, Err(AuthError::AccessDenied)),
            Err(ApiError::Canceled)
        );
        assert!(state.begin_login().is_ok());
    }

    #[test]
    fn disconnect_drops_a_catalog_response_in_flight() {
        struct DelayedTransport(mpsc::Sender<()>, mpsc::Receiver<()>);

        impl HttpTransport for DelayedTransport {
            fn get(&self, _url: &url::Url, _bearer: &str) -> Result<HttpResponse, ApiError> {
                self.0.send(()).unwrap();
                self.1.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(HttpResponse {
                    status: 200,
                    body: r#"{"items":[]}"#.to_owned(),
                })
            }
        }

        let now = Instant::now();
        let mut session = SessionStore::new();
        session.set_token(token(now));
        let state = StudioState::with_session(session);
        let worker_state = state.clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            worker_state.playlists(
                &DelayedTransport(entered_tx, release_rx),
                PlaylistsInput { cursor: None },
                now,
            )
        });
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        state.disconnect().unwrap();
        release_tx.send(()).unwrap();
        assert_eq!(worker.join().unwrap(), Err("signed_out"));
    }

    #[test]
    fn canceled_login_before_worker_start_and_after_shutdown() {
        let state = StudioState::new();
        let attempt = state.begin_login().unwrap();
        // Cancel before the worker gets a chance to read credentials or open a browser.
        state.disconnect().unwrap();
        assert!(attempt.load(Ordering::Acquire));
        assert_eq!(
            state.finish_login(&attempt, Ok(token(Instant::now()))),
            Err(ApiError::Canceled)
        );
        assert_eq!(state.connect(), Err("signed_out"));

        // After shutdown, no new login attempt can start and no late result is accepted.
        let pending = state.begin_login().unwrap();
        state.shutdown().unwrap();
        assert!(pending.load(Ordering::Acquire));
        assert_eq!(state.begin_login().unwrap_err(), ApiError::Canceled);
        assert_eq!(
            state.finish_login(&pending, Ok(token(Instant::now()))),
            Err(ApiError::Canceled)
        );
        assert_eq!(state.connect(), Err("signed_out"));
    }

    #[test]
    fn select_stays_available_during_in_flight_catalog_request() {
        struct ScriptedTransport {
            entered: mpsc::Sender<()>,
            release: mpsc::Receiver<()>,
        }

        impl HttpTransport for ScriptedTransport {
            fn get(&self, url: &url::Url, _bearer: &str) -> Result<HttpResponse, ApiError> {
                if url.path() == "/youtube/v3/playlists" {
                    self.entered.send(()).unwrap();
                    self.release.recv_timeout(Duration::from_secs(5)).unwrap();
                    return Ok(HttpResponse {
                        status: 200,
                        body: r#"{"items":[]}"#.to_owned(),
                    });
                }
                Ok(HttpResponse {
                    status: 200,
                    body: r#"{"items":[{"id":{"videoId":"vid00000001"},"snippet":{"title":"Song","channelTitle":"Artist"}}]}"#.to_owned(),
                })
            }
        }

        let now = Instant::now();
        let mut session = SessionStore::new();
        session.set_token(token(now));
        let state = StudioState::with_session(session);
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let transport = ScriptedTransport {
            entered: entered_tx,
            release: release_rx,
        };

        let page = state
            .search(
                &transport,
                SearchInput {
                    query: "song".to_owned(),
                    cursor: None,
                },
                now,
            )
            .unwrap();
        let track_ref = page.items[0].track_ref.clone();

        let worker_state = state.clone();
        let worker = thread::spawn(move || {
            worker_state.playlists(&transport, PlaylistsInput { cursor: None }, now)
        });
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        // While playlists request is waiting on the network, selecting a displayed track succeeds.
        assert_eq!(
            state.select(SelectInput { track_ref }, now),
            Ok(StatusResponse { status: "opened" })
        );
        assert!(state.is_player_open());

        release_tx.send(()).unwrap();
        assert!(worker.join().unwrap().is_ok());
    }
}
