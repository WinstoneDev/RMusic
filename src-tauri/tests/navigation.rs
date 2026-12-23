use rmusic::navigation::{Navigation, Policy};
use url::Url;

fn url(value: &str) -> Url {
    Url::parse(value).expect("fixture URL")
}

#[test]
fn closed_production_allowlist() {
    let account = Policy::production(true);
    let guest = Policy::production(false);
    for value in [
        "https://music.youtube.com/",
        "https://consent.google.com/",
        "https://consent.youtube.com/",
    ] {
        assert!(account.allows(&url(value)));
        assert!(guest.allows(&url(value)));
    }
    for value in [
        "https://accounts.google.com/",
        "https://accounts.youtube.com/",
        "https://www.youtube.com/signin",
        "https://youtube.com/signin_prompt",
    ] {
        assert!(account.allows(&url(value)));
        assert!(!guest.allows(&url(value)));
    }
    for value in [
        "http://music.youtube.com/",
        "https://music.youtube.com.evil.example/",
        "https://music.youtube.com./",
        "https://music.youtube.com:444/",
        "https://user@music.youtube.com/",
        "https://youtube.com/signin/extra",
        "https://accounts.google.com.evil.example/",
        "about:blank",
    ] {
        assert!(!account.allows(&url(value)));
    }
}

#[test]
fn navigation_completion_uses_current_attempt_once() {
    let music = url("https://music.youtube.com/");
    let account = url("https://accounts.google.com/");
    let policy = Policy::production(true);
    let mut state = Navigation::default();
    state.start(1, Some(music.origin()));
    state.start(2, Some(account.origin()));
    assert_eq!(state.finish(1, true, Some(&account), &policy), None);
    assert_eq!(
        state.finish(2, true, Some(&account), &policy).as_deref(),
        Some("accounts.google.com")
    );
    assert_eq!(state.finish(2, true, Some(&account), &policy), None);
    state.start(3, Some(music.origin()));
    state.start(3, Some(account.origin()));
    assert_eq!(state.finish(3, true, Some(&music), &policy), None);
    assert_eq!(state.finish(3, true, Some(&account), &policy), None);
    state.start(4, Some(music.origin()));
    state.start(4, Some(account.origin()));
    assert_eq!(
        state.finish(4, true, Some(&account), &policy).as_deref(),
        Some("accounts.google.com")
    );
}

#[test]
fn invalid_and_failed_attempts_cannot_confirm() {
    let music = url("https://music.youtube.com/");
    let policy = Policy::production(true);
    let mut state = Navigation::default();
    for (id, success, source) in [(1, false, Some(&music)), (2, true, None)] {
        state.start(id, Some(music.origin()));
        assert_eq!(state.finish(id, success, source, &policy), None);
        assert_eq!(state.finish(id, true, Some(&music), &policy), None);
    }
    state.start(3, Some(music.origin()));
    state.start(3, None);
    assert_eq!(state.finish(3, true, Some(&music), &policy), None);
    state.start(4, Some(music.origin()));
    state.invalidate();
    assert_eq!(state.finish(4, true, Some(&music), &policy), None);
}
