use rmusic::{
    api::ApiError,
    catalog::{Catalog, CatalogPage, CatalogTrack},
    commands::{validate_caller, EmptyInput, SearchInput, SelectInput, StudioState, TrendsInput},
};
use std::cell::RefCell;

/// Catalogue factice : sans pochette, donc sans aucun accès réseau.
#[derive(Default)]
struct FakeCatalog {
    seen: RefCell<Vec<(String, Option<String>)>>,
}

fn track(video_id: &str) -> CatalogTrack {
    CatalogTrack {
        video_id: video_id.to_owned(),
        title: "Titre".to_owned(),
        artist: "Artiste".to_owned(),
        available: true,
        thumbnail_url: None,
    }
}

impl Catalog for FakeCatalog {
    fn search(&self, query: &str, continuation: Option<&str>) -> Result<CatalogPage, ApiError> {
        self.seen
            .borrow_mut()
            .push((query.to_owned(), continuation.map(str::to_owned)));
        if query == "refus" {
            return Err(ApiError::Blocked);
        }
        Ok(match continuation {
            None => CatalogPage {
                tracks: vec![track("vid00000001")],
                continuation: Some("suite-secrete".to_owned()),
            },
            Some(_) => CatalogPage {
                tracks: vec![track("vid00000002")],
                continuation: None,
            },
        })
    }

    fn trends(&self, region: &str) -> Result<Vec<CatalogTrack>, ApiError> {
        assert_eq!(region, "FR");
        Ok(vec![track("vid00000003")])
    }
}

fn search(query: &str, cursor: Option<String>) -> SearchInput {
    SearchInput {
        query: query.to_owned(),
        cursor,
    }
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
    assert!(serde_json::from_str::<TrendsInput>(r#"{"regionCode":"FR","x":1}"#).is_err());
    assert!(
        serde_json::from_str::<SelectInput>(r#"{"trackRef":"trk_1","url":"https://evil"}"#)
            .is_err()
    );
    let state = StudioState::new();
    assert_eq!(
        state.resolve_track_video("https://www.youtube.com/watch?v=abc12345678"),
        Err("invalid")
    );
}

#[test]
fn search_works_without_account_and_exposes_only_opaque_references() {
    let state = StudioState::new();
    let catalog = FakeCatalog::default();
    let page = state.search(&catalog, search(" song ", None)).unwrap();
    let json = serde_json::to_string(&page).unwrap();
    assert!(!json.contains("vid00000001") && !json.contains("suite-secrete"));

    let track_ref = &page.items[0].track_ref;
    assert_eq!(state.resolve_track_video(track_ref).unwrap(), "vid00000001");
    assert_eq!(
        state
            .resolve_official_watch_url(track_ref)
            .unwrap()
            .as_str(),
        "https://www.youtube.com/watch?v=vid00000001"
    );

    let next = state.search(&catalog, search("song", page.next)).unwrap();
    assert_ne!(next.items[0].track_ref, *track_ref);
    assert_eq!(next.next, None);
    assert_eq!(
        catalog.seen.borrow().last().unwrap().1.as_deref(),
        Some("suite-secrete")
    );
}

#[test]
fn a_cursor_belongs_to_its_own_search() {
    let state = StudioState::new();
    let catalog = FakeCatalog::default();
    let page = state.search(&catalog, search("song", None)).unwrap();
    for input in [
        search("autre", page.next),
        search("song", Some("cur_999".to_owned())),
        search("  ", None),
        search(&"a".repeat(201), None),
    ] {
        assert_eq!(state.search(&catalog, input), Err("invalid"));
    }
    assert_eq!(catalog.seen.borrow().len(), 1);
    assert_eq!(
        state.search(&catalog, search("refus", None)),
        Err("blocked")
    );
}

#[test]
fn a_reference_from_an_earlier_session_never_plays_another_track() {
    let catalog = FakeCatalog::default();
    let old = StudioState::new()
        .search(&catalog, search("song", None))
        .unwrap();
    let state = StudioState::new();
    assert_eq!(
        state.resolve_track_video(&old.items[0].track_ref),
        Err("unavailable")
    );
    let again = state.search(&catalog, search("song", None)).unwrap();
    assert_eq!(again.items[0].track_ref, old.items[0].track_ref);
}

#[test]
fn trends_validate_the_region() {
    let state = StudioState::new();
    let trends = |region: &str| {
        state.music_trends(
            &FakeCatalog::default(),
            TrendsInput {
                region_code: region.to_owned(),
            },
        )
    };
    assert_eq!(trends("fr").unwrap().items.len(), 1);
    assert_eq!(trends("F1"), Err("invalid"));
    assert_eq!(trends("FRA"), Err("invalid"));
}
