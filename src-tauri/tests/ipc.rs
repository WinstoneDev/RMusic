use rmusic::{
    api::{ApiError, HttpResponse, HttpTransport},
    auth::{AccessToken, SessionStore, YOUTUBE_READONLY_SCOPE},
    commands::{
        validate_caller, EmptyInput, PlaylistsInput, SearchInput, SelectInput, StudioState,
        TracksInput,
    },
};
use std::{cell::RefCell, collections::VecDeque, time::Instant};
use url::Url;

const DUMMY_SECRET_TOKEN: &str = "ya29.dummy-secret-token-never-expose-over-ipc";

struct MockTransport {
    responses: RefCell<VecDeque<Result<HttpResponse, ApiError>>>,
}

impl MockTransport {
    fn new(responses: Vec<Result<HttpResponse, ApiError>>) -> Self {
        Self {
            responses: RefCell::new(responses.into()),
        }
    }
}

impl HttpTransport for MockTransport {
    fn get(&self, url: &Url, bearer_header: &str) -> Result<HttpResponse, ApiError> {
        assert_eq!(url.scheme(), "https");
        assert!(bearer_header.starts_with("Bearer "));
        self.responses
            .borrow_mut()
            .pop_front()
            .expect("missing mocked response")
    }
}

fn signed_in_state(now: Instant) -> StudioState {
    let mut store = SessionStore::new();
    let json = format!(
        r#"{{"access_token":"{DUMMY_SECRET_TOKEN}","token_type":"Bearer","expires_in":3600,"scope":"{YOUTUBE_READONLY_SCOPE}"}}"#
    );
    store.set_token(AccessToken::from_token_response(&json, now).unwrap());
    StudioState::with_session(store)
}

#[test]
fn rejects_remote_origins_subframes_and_non_studio_windows() {
    assert!(validate_caller("studio", true, "http://tauri.localhost").is_ok());
    assert!(validate_caller("studio", true, "tauri://localhost").is_ok());

    assert_eq!(
        validate_caller("player", true, "http://tauri.localhost"),
        Err("invalid")
    );
    assert_eq!(
        validate_caller("main", true, "http://tauri.localhost"),
        Err("invalid")
    );
    assert_eq!(
        validate_caller("studio", false, "http://tauri.localhost"),
        Err("invalid")
    );
    assert_eq!(
        validate_caller("studio", true, "https://www.youtube.com"),
        Err("invalid")
    );
    assert_eq!(
        validate_caller("studio", true, "https://music.youtube.com"),
        Err("invalid")
    );
}

#[test]
fn denies_unexpected_fields_and_url_injection() {
    assert!(serde_json::from_str::<EmptyInput>(r#"{"extra":true}"#).is_err());
    assert!(serde_json::from_str::<SearchInput>(r#"{"query":"hi","extra":1}"#).is_err());
    assert!(serde_json::from_str::<PlaylistsInput>(r#"{"unknown":"x"}"#).is_err());
    assert!(serde_json::from_str::<TracksInput>(r#"{"playlistRef":"pl_1","extra":1}"#).is_err());
    assert!(
        serde_json::from_str::<SelectInput>(r#"{"trackRef":"trk_1","url":"https://evil"}"#)
            .is_err()
    );

    let now = Instant::now();
    let state = signed_in_state(now);
    assert_eq!(
        state
            .select(
                SelectInput {
                    track_ref: "https://www.youtube.com/watch?v=abc12345678".to_owned(),
                    bounds: None,
                },
                now
            )
            .unwrap_err(),
        "invalid"
    );
    assert!(!state.is_player_open());
}

#[test]
fn exercises_all_seven_commands_without_leaking_token_and_invalidates_after_disconnect() {
    let now = Instant::now();
    let state = signed_in_state(now);
    let transport = MockTransport::new(vec![
        Ok(HttpResponse {
            status: 200,
            body: r#"{"items":[{"id":{"videoId":"vid00000001"},"snippet":{"title":"Song","channelTitle":"Artist"}}]}"#.to_owned(),
        }),
        Ok(HttpResponse {
            status: 200,
            body: r#"{"items":[{"id":"PL_abc","snippet":{"title":"List"}}]}"#.to_owned(),
        }),
        Ok(HttpResponse {
            status: 200,
            body: r#"{"items":[{"snippet":{"title":"Item","videoOwnerChannelTitle":"Ch","resourceId":{"videoId":"vid00000002"}}}]}"#.to_owned(),
        }),
    ]);

    let connected = state.connect().unwrap();
    assert_eq!(connected.status, "connected");

    let search = state
        .search(
            &transport,
            SearchInput {
                query: "song".to_owned(),
                cursor: None,
            },
            now,
        )
        .unwrap();
    assert!(!serde_json::to_string(&search)
        .unwrap()
        .contains(DUMMY_SECRET_TOKEN));

    let playlists = state
        .playlists(&transport, PlaylistsInput { cursor: None }, now)
        .unwrap();
    assert!(!serde_json::to_string(&playlists)
        .unwrap()
        .contains(DUMMY_SECRET_TOKEN));

    let tracks = state
        .tracks(
            &transport,
            TracksInput {
                playlist_ref: playlists.items[0].playlist_ref.clone(),
                cursor: None,
            },
            now,
        )
        .unwrap();
    assert!(!serde_json::to_string(&tracks)
        .unwrap()
        .contains(DUMMY_SECRET_TOKEN));

    let track_ref = tracks.items[0].track_ref.clone();
    let opened = state
        .select(
            SelectInput {
                track_ref: track_ref.clone(),
                bounds: None,
            },
            now,
        )
        .unwrap();
    assert_eq!(opened.status, "opened");
    assert!(state.is_player_open());

    let closed = state.close_player().unwrap();
    assert_eq!(closed.status, "closed");
    assert!(!state.is_player_open());

    let disconnected = state.disconnect().unwrap();
    assert_eq!(disconnected.status, "disconnected");

    // Stale ref and API calls must fail after disconnect.
    assert_eq!(
        state
            .select(
                SelectInput {
                    track_ref,
                    bounds: None,
                },
                now,
            )
            .unwrap_err(),
        "signed_out"
    );
    assert_eq!(
        state
            .search(
                &transport,
                SearchInput {
                    query: "song".to_owned(),
                    cursor: None,
                },
                now,
            )
            .unwrap_err(),
        "signed_out"
    );
}
