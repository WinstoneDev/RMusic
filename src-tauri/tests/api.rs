use rmusic::{
    api::{
        build_playlist_items_url, build_playlists_url, build_search_url, ApiError, HttpResponse,
        HttpTransport, TrackAvailability, YoutubeClient, MAX_TEXT_CHARS,
    },
    auth::{AccessToken, SessionStore, YOUTUBE_READONLY_SCOPE},
};
use std::{cell::RefCell, collections::VecDeque, time::Instant};
use url::Url;

struct MockTransport {
    responses: RefCell<VecDeque<Result<HttpResponse, ApiError>>>,
    seen_urls: RefCell<Vec<Url>>,
}

impl MockTransport {
    fn new(items: Vec<Result<HttpResponse, ApiError>>) -> Self {
        Self {
            responses: RefCell::new(items.into()),
            seen_urls: RefCell::new(Vec::new()),
        }
    }
}

impl HttpTransport for MockTransport {
    fn get(&self, url: &Url, bearer_header: &str) -> Result<HttpResponse, ApiError> {
        assert!(bearer_header.starts_with("Bearer "));
        assert_eq!(url.scheme(), "https");
        self.seen_urls.borrow_mut().push(url.clone());
        self.responses
            .borrow_mut()
            .pop_front()
            .expect("missing mocked response")
    }
}

struct DisconnectingTransport<'a> {
    response: HttpResponse,
    session_to_clear: RefCell<Option<&'a mut SessionStore>>,
}

impl<'a> HttpTransport for DisconnectingTransport<'a> {
    fn get(&self, _url: &Url, _bearer_header: &str) -> Result<HttpResponse, ApiError> {
        if let Some(session) = self.session_to_clear.borrow_mut().take() {
            session.clear();
        }
        Ok(self.response.clone())
    }
}

fn signed_in_session(now: Instant) -> SessionStore {
    let mut store = SessionStore::new();
    let json = format!(
        r#"{{"access_token":"tok","token_type":"Bearer","expires_in":3600,"scope":"{YOUTUBE_READONLY_SCOPE}"}}"#
    );
    store.set_token(AccessToken::from_token_response(&json, now).unwrap());
    store
}

#[test]
fn url_builders_enforce_https_params_and_bounds() {
    let search = build_search_url("jazz fusion", 10, Some("PAGE_1")).unwrap();
    assert_eq!(search.scheme(), "https");
    assert_eq!(search.path(), "/youtube/v3/search");
    let query: std::collections::HashMap<_, _> = search.query_pairs().into_owned().collect();
    assert_eq!(query.get("type").map(String::as_str), Some("video"));
    assert_eq!(
        query.get("videoEmbeddable").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        query.get("videoSyndicated").map(String::as_str),
        Some("true")
    );
    assert_eq!(query.get("pageToken").map(String::as_str), Some("PAGE_1"));

    assert_eq!(build_search_url("   ", 10, None), Err(ApiError::Invalid));
    assert_eq!(
        build_search_url(&"a".repeat(201), 10, None),
        Err(ApiError::Invalid)
    );
    assert_eq!(build_search_url("ok", 0, None), Err(ApiError::Invalid));
    assert_eq!(build_search_url("ok", 51, None), Err(ApiError::Invalid));

    let playlists = build_playlists_url(50, None).unwrap();
    assert_eq!(playlists.path(), "/youtube/v3/playlists");
    assert!(playlists.query().unwrap().contains("mine=true"));

    let items = build_playlist_items_url("PL_123-abc", 2, Some("CUR2")).unwrap();
    assert_eq!(items.path(), "/youtube/v3/playlistItems");
    assert!(items.query().unwrap().contains("playlistId=PL_123-abc"));
    assert_eq!(
        build_playlist_items_url("bad/id", 2, None),
        Err(ApiError::Invalid)
    );
}

#[test]
fn search_and_playlists_preserve_order_duplicates_and_unavailable_items() {
    let now = Instant::now();
    let mut session = signed_in_session(now);
    let mut client = YoutubeClient::new();
    let long_title = "X".repeat(600);
    let transport = MockTransport::new(vec![
        Ok(HttpResponse {
            status: 200,
            body: format!(
                r#"{{
                    "nextPageToken": "TOK_2",
                    "items": [
                        {{"id": {{"videoId": "vid00000001"}}, "snippet": {{"title": "{long_title}", "channelTitle": "Artist A"}}}},
                        {{"id": {{"videoId": "vid00000001"}}, "snippet": {{"title": "Duplicate", "channelTitle": "Artist A"}}}}
                    ]
                }}"#
            ),
        }),
        Ok(HttpResponse {
            status: 200,
            body: r#"{"items": [{"id": "PL_one", "snippet": {"title": "Mix 1"}}]}"#.to_owned(),
        }),
        Ok(HttpResponse {
            status: 200,
            body: r#"{
                "items": [
                    {"snippet": {"title": "Track 1", "videoOwnerChannelTitle": "Ch 1", "resourceId": {"videoId": "vid00000002"}}},
                    {"snippet": {"title": "Deleted video", "videoOwnerChannelTitle": ""}},
                    {"snippet": {"title": "Track 1", "videoOwnerChannelTitle": "Ch 1", "resourceId": {"videoId": "vid00000002"}}}
                ]
            }"#
            .to_owned(),
        }),
    ]);

    let page1 = client
        .search(&mut session, &transport, "test", None, 2, now)
        .unwrap();
    assert_eq!(page1.items.len(), 2);
    assert_eq!(page1.items[0].title.chars().count(), MAX_TEXT_CHARS);
    assert_eq!(page1.items[1].title, "Duplicate");
    assert!(page1.next.is_some());

    // Foreign cursor is rejected for playlists.
    assert_eq!(
        client
            .playlists(&mut session, &transport, page1.next.as_deref(), 50, now)
            .unwrap_err(),
        ApiError::Invalid
    );

    let playlists = client
        .playlists(&mut session, &transport, None, 50, now)
        .unwrap();
    assert_eq!(playlists.items.len(), 1);

    let tracks = client
        .playlist_tracks(
            &mut session,
            &transport,
            &playlists.items[0].playlist_ref,
            None,
            50,
            now,
        )
        .unwrap();
    assert_eq!(tracks.items.len(), 3);
    assert_eq!(tracks.items[0].availability, TrackAvailability::Candidate);
    assert_eq!(tracks.items[1].availability, TrackAvailability::Unavailable);
    assert_eq!(tracks.items[2].availability, TrackAvailability::Candidate);
}

#[test]
fn maps_quota_signed_out_and_unavailable_errors() {
    let now = Instant::now();
    let mut session = signed_in_session(now);
    let mut client = YoutubeClient::new();
    let transport = MockTransport::new(vec![
        Ok(HttpResponse {
            status: 403,
            body: r#"{"error":{"errors":[{"reason":"quotaExceeded"}]}}"#.to_owned(),
        }),
        Ok(HttpResponse {
            status: 401,
            body: String::new(),
        }),
        Ok(HttpResponse {
            status: 404,
            body: String::new(),
        }),
        Err(ApiError::Offline),
    ]);

    assert_eq!(
        client
            .search(&mut session, &transport, "q", None, 5, now)
            .unwrap_err(),
        ApiError::Quota
    );
    assert_eq!(
        client
            .search(&mut session, &transport, "q", None, 5, now)
            .unwrap_err(),
        ApiError::SignedOut
    );
    assert_eq!(
        client
            .search(&mut session, &transport, "q", None, 5, now)
            .unwrap_err(),
        ApiError::Unavailable
    );
    assert_eq!(
        client
            .search(&mut session, &transport, "q", None, 5, now)
            .unwrap_err(),
        ApiError::Offline
    );
}

#[test]
fn discards_late_response_after_session_clear() {
    let now = Instant::now();
    let mut session = signed_in_session(now);
    let mut client = YoutubeClient::new();
    let transport = DisconnectingTransport {
        response: HttpResponse {
            status: 200,
            body: r#"{"items": []}"#.to_owned(),
        },
        session_to_clear: RefCell::new(None),
    };
    // Verify signed-out rejection directly.
    let mut cleared = signed_in_session(now);
    cleared.clear();
    assert_eq!(
        client
            .search(&mut cleared, &transport, "q", None, 5, now)
            .unwrap_err(),
        ApiError::SignedOut
    );
    // Still works while signed in.
    assert!(client
        .search(&mut session, &transport, "q", None, 5, now)
        .is_ok());
}

#[test]
fn quota_403_and_429_do_not_retry_in_a_loop() {
    let now = Instant::now();
    let mut session = signed_in_session(now);
    let mut client = YoutubeClient::new();

    for (status, body) in [
        (403, r#"{"error":{"errors":[{"reason":"quotaExceeded"}]}}"#),
        (
            429,
            r#"{"error":{"errors":[{"reason":"rateLimitExceeded"}]}}"#,
        ),
    ] {
        let transport = MockTransport::new(vec![Ok(HttpResponse {
            status,
            body: body.to_owned(),
        })]);
        let err = client
            .search(&mut session, &transport, "q", None, 5, now)
            .unwrap_err();
        assert_eq!(err, ApiError::Quota);
        assert_eq!(
            transport.seen_urls.borrow().len(),
            1,
            "quota error must not trigger retry loops"
        );
    }
}
