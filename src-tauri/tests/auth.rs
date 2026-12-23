use rmusic::auth::{
    has_exact_readonly_scope, AccessToken, AuthError, AuthorizationRequest, LoopbackCallback,
    PkceChallenge, SessionStore, YOUTUBE_READONLY_SCOPE,
};
use std::{
    io::{Read, Write},
    net::TcpStream,
    thread,
    time::{Duration, Instant},
};

fn send_http_get(redirect_uri: &str, query: &str) -> std::io::Result<String> {
    let url = url::Url::parse(redirect_uri).unwrap();
    let addr = format!("127.0.0.1:{}", url.port().unwrap());
    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    write!(
        stream,
        "GET {}?{} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        url.path(),
        query
    )?;
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    Ok(response)
}

#[test]
fn pkce_s256_matches_rfc7636_vector() {
    // RFC 7636 Appendix B test vector.
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_owned();
    let pkce = PkceChallenge::from_verifier(verifier);
    assert_eq!(
        pkce.challenge,
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    assert!(!format!("{pkce:?}").contains("dBjftJeZ4CVP"));
}

#[test]
fn authorization_url_requests_readonly_without_offline_access() {
    let pkce = PkceChallenge::generate().unwrap();
    let request = AuthorizationRequest::build(
        "test-client-id",
        "http://127.0.0.1:12345/callback",
        &pkce,
        "opaque-state-value".to_owned(),
    )
    .unwrap();
    let pairs: std::collections::HashMap<_, _> = request.url.query_pairs().into_owned().collect();
    assert_eq!(
        pairs.get("scope").map(String::as_str),
        Some(YOUTUBE_READONLY_SCOPE)
    );
    assert_eq!(
        pairs.get("code_challenge_method").map(String::as_str),
        Some("S256")
    );
    assert_eq!(pairs.get("response_type").map(String::as_str), Some("code"));
    assert!(!pairs.contains_key("access_type"));
    assert!(!format!("{request:?}").contains("opaque-state-value"));
}

#[test]
fn access_token_enforces_exact_scope_ignores_refresh_and_redacts_debug() {
    let now = Instant::now();
    let valid_json = format!(
        r#"{{"access_token":"secret-token-123","token_type":"Bearer","expires_in":3600,"refresh_token":"ignored-refresh-456","scope":"{YOUTUBE_READONLY_SCOPE}"}}"#
    );
    let token = AccessToken::from_token_response(&valid_json, now).unwrap();
    let debug = format!("{token:?}");
    assert!(!debug.contains("secret-token-123"));
    assert!(!debug.contains("ignored-refresh-456"));
    assert_eq!(
        token.bearer_header_value(now).unwrap(),
        "Bearer secret-token-123"
    );
    assert_eq!(
        token.bearer_header_value(now + Duration::from_secs(3600)),
        Err(AuthError::Expired)
    );

    assert!(has_exact_readonly_scope(YOUTUBE_READONLY_SCOPE));
    assert!(!has_exact_readonly_scope(&format!(
        "{YOUTUBE_READONLY_SCOPE} https://www.googleapis.com/auth/youtube.force-ssl"
    )));
    assert!(!has_exact_readonly_scope("openid email"));

    let broadened = format!(
        r#"{{"access_token":"t","token_type":"Bearer","expires_in":3600,"scope":"{YOUTUBE_READONLY_SCOPE} email"}}"#
    );
    assert_eq!(
        AccessToken::from_token_response(&broadened, now).unwrap_err(),
        AuthError::InvalidScope
    );
}

#[test]
fn session_store_invalidates_generation_on_clear_and_expiry() {
    let now = Instant::now();
    let mut store = SessionStore::new();
    let json = format!(
        r#"{{"access_token":"tok","token_type":"Bearer","expires_in":60,"scope":"{YOUTUBE_READONLY_SCOPE}"}}"#
    );
    let g1 = store.set_token(AccessToken::from_token_response(&json, now).unwrap());
    assert!(store.is_generation_current(g1));
    assert!(store.active_token(now).is_ok());

    let g2 = store.clear();
    assert_ne!(g1, g2);
    assert!(!store.is_generation_current(g1));
    assert_eq!(store.active_token(now).unwrap_err(), AuthError::SignedOut);

    let g3 = store.set_token(AccessToken::from_token_response(&json, now).unwrap());
    assert!(store.is_generation_current(g3));
    assert_eq!(
        store
            .active_token(now + Duration::from_secs(60))
            .unwrap_err(),
        AuthError::Expired
    );
    assert!(!store.is_generation_current(g3));
}

#[test]
fn loopback_accepts_valid_callback_once_and_closes_port() {
    let callback = LoopbackCallback::bind().unwrap();
    let redirect = callback.redirect_uri().to_owned();
    let handle =
        thread::spawn(move || callback.wait_for_code("expected-state", Duration::from_secs(5)));
    thread::sleep(Duration::from_millis(30));

    let response = send_http_get(&redirect, "state=expected-state&code=auth-code-42").unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert_eq!(handle.join().unwrap().unwrap(), "auth-code-42");

    // Port must be closed immediately after the callback (replay rejected).
    assert!(send_http_get(&redirect, "state=expected-state&code=auth-code-42").is_err());
}

#[test]
fn loopback_rejects_invalid_state_cancel_and_timeout() {
    let callback = LoopbackCallback::bind().unwrap();
    let redirect = callback.redirect_uri().to_owned();
    let handle =
        thread::spawn(move || callback.wait_for_code("right-state", Duration::from_secs(5)));
    thread::sleep(Duration::from_millis(30));
    let response = send_http_get(&redirect, "state=wrong-state&code=auth-code-42").unwrap();
    assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
    assert_eq!(handle.join().unwrap().unwrap_err(), AuthError::InvalidState);

    let callback = LoopbackCallback::bind().unwrap();
    let cancel = callback.cancel_handle();
    let handle = thread::spawn(move || callback.wait_for_code("state", Duration::from_secs(5)));
    thread::sleep(Duration::from_millis(30));
    cancel.store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(handle.join().unwrap().unwrap_err(), AuthError::Canceled);

    let callback = LoopbackCallback::bind().unwrap();
    assert_eq!(
        callback
            .wait_for_code("state", Duration::from_millis(40))
            .unwrap_err(),
        AuthError::Expired
    );
}
