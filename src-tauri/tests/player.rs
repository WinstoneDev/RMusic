#![cfg(feature = "player-bench")]

use rmusic::{
    api::{HttpResponse, HttpTransport},
    auth::{AccessToken, SessionStore, YOUTUBE_READONLY_SCOPE},
    commands::{validate_caller, SearchInput, SelectInput, StudioState},
    player::{official_link, player_url},
};
use std::time::{Duration, Instant};
use url::Url;

struct StaticSearchTransport;

impl HttpTransport for StaticSearchTransport {
    fn get(&self, _url: &Url, _bearer_header: &str) -> Result<HttpResponse, rmusic::api::ApiError> {
        Ok(HttpResponse {
            status: 200,
            body: r#"{"items":[{"id":{"videoId":"a_B-cDe0001"},"snippet":{"title":"Sample","channelTitle":"Artist"}}]}"#.to_owned(),
        })
    }
}

#[test]
fn embeds_only_an_exact_video_id() {
    let url = player_url("a_B-cDe0001").unwrap();
    assert_eq!(url.as_str(), "https://www.youtube.com/embed/a_B-cDe0001");
    for invalid in [
        "short",
        " a_B-cDe000",
        "a_B-cDe00/1",
        "a_B-cDe00?1",
        "a_B-cDe00é",
        "a_B-cDe00%1",
    ] {
        assert!(player_url(invalid).is_none());
    }
}

#[test]
fn opens_only_canonical_official_links() {
    let url = Url::parse("https://www.youtube.com/watch?v=a_B-cDe0001&feature=emb_logo").unwrap();
    assert_eq!(
        official_link(&url).unwrap().as_str(),
        "https://www.youtube.com/watch?v=a_B-cDe0001&feature=emb_logo"
    );
    for link in [
        "https://www.youtube.com/channel/UCabc",
        "https://www.youtube.com/@artist",
        "https://support.google.com/youtube/answer/171780?hl=fr",
        "https://youtu.be/a_B-cDe0001?t=8",
    ] {
        let url = Url::parse(link).unwrap();
        assert_eq!(official_link(&url), Some(url));
    }
    for untrusted in [
        "https://www.youtube.com.example.invalid/watch?v=a_B-cDe0001",
        "https://user@www.youtube.com/watch?v=a_B-cDe0001",
        "https://www.youtube.com:8443/watch?v=a_B-cDe0001",
        "http://www.youtube.com/watch?v=a_B-cDe0001",
        "https://www.youtube.com/redirect?q=https://example.invalid",
        "https://www.youtube.com/watch?v=wrong",
    ] {
        assert!(official_link(&Url::parse(untrusted).unwrap()).is_none());
    }
}

#[test]
fn player_lifecycle_rejects_expired_session_and_remote_privilege() {
    assert_eq!(
        validate_caller("player", true, "http://tauri.localhost"),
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

    let now = Instant::now();
    let mut store = SessionStore::new();
    let json = format!(
        r#"{{"access_token":"ya29.recette-dummy","token_type":"Bearer","expires_in":10,"scope":"{YOUTUBE_READONLY_SCOPE}"}}"#
    );
    store.set_token(AccessToken::from_token_response(&json, now).unwrap());
    let state = StudioState::with_session(store);

    let page = state
        .search(
            &StaticSearchTransport,
            SearchInput {
                query: "sample".to_owned(),
                cursor: None,
            },
            now,
        )
        .unwrap();
    let track_ref = page.items[0].track_ref.clone();

    assert_eq!(
        state
            .select(
                SelectInput {
                    track_ref: track_ref.clone(),
                    bounds: None,
                },
                now
            )
            .unwrap()
            .status,
        "opened"
    );
    assert!(state.is_player_open());

    assert_eq!(state.close_player().unwrap().status, "closed");
    assert!(!state.is_player_open());

    // After token expiry, opening the player must fail cleanly with signed_out.
    let after_expiry = now + Duration::from_secs(11);
    assert_eq!(
        state
            .select(
                SelectInput {
                    track_ref,
                    bounds: None,
                },
                after_expiry,
            )
            .unwrap_err(),
        "signed_out"
    );
    assert!(!state.is_player_open());
}
