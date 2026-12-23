use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fmt,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use url::Url;

pub const YOUTUBE_READONLY_SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
pub const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const CALLBACK_PATH: &str = "/callback";
const MAX_REQUEST_LINE_BYTES: usize = 4096;
const MAX_STATE_LEN: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthError {
    InvalidState,
    Replay,
    Canceled,
    Expired,
    InvalidScope,
    AccessDenied,
    InvalidResponse,
    SignedOut,
    Io,
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidState => "invalid oauth state",
            Self::Replay => "oauth callback replayed",
            Self::Canceled => "oauth authorization canceled",
            Self::Expired => "oauth authorization expired",
            Self::InvalidScope => "oauth scope rejected",
            Self::AccessDenied => "oauth access denied",
            Self::InvalidResponse => "invalid oauth response",
            Self::SignedOut => "not signed in",
            Self::Io => "oauth loopback error",
        };
        f.write_str(message)
    }
}

impl std::error::Error for AuthError {}

pub struct PkceChallenge {
    verifier: String,
    pub challenge: String,
}

impl PkceChallenge {
    pub fn generate() -> Result<Self, AuthError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| AuthError::Io)?;
        let verifier = URL_SAFE_NO_PAD.encode(bytes);
        Ok(Self::from_verifier(verifier))
    }

    pub fn from_verifier(verifier: String) -> Self {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        Self {
            verifier,
            challenge,
        }
    }

    pub fn verifier(&self) -> &str {
        &self.verifier
    }
}

impl fmt::Debug for PkceChallenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PkceChallenge")
            .field("verifier", &"[REDACTED]")
            .field("challenge", &self.challenge)
            .finish()
    }
}

impl Drop for PkceChallenge {
    fn drop(&mut self) {
        clear_string(&mut self.verifier);
    }
}

pub fn generate_state() -> Result<String, AuthError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| AuthError::Io)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub struct AuthorizationRequest {
    state: String,
    pub url: Url,
}

impl AuthorizationRequest {
    pub fn build(
        client_id: &str,
        redirect_uri: &str,
        pkce: &PkceChallenge,
        state: String,
    ) -> Result<Self, AuthError> {
        if client_id.is_empty()
            || redirect_uri.is_empty()
            || state.is_empty()
            || state.len() > MAX_STATE_LEN
        {
            return Err(AuthError::InvalidResponse);
        }
        let redirect = Url::parse(redirect_uri).map_err(|_| AuthError::InvalidResponse)?;
        if redirect.scheme() != "http"
            || redirect.host_str() != Some("127.0.0.1")
            || redirect.port().is_none()
            || !redirect.username().is_empty()
            || redirect.password().is_some()
            || redirect.path() != CALLBACK_PATH
            || redirect.query().is_some()
            || redirect.fragment().is_some()
        {
            return Err(AuthError::InvalidResponse);
        }
        let mut url = Url::parse(GOOGLE_AUTH_ENDPOINT).map_err(|_| AuthError::InvalidResponse)?;
        url.query_pairs_mut()
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", YOUTUBE_READONLY_SCOPE)
            .append_pair("code_challenge", &pkce.challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state);
        Ok(Self { state, url })
    }

    pub fn state(&self) -> &str {
        &self.state
    }
}

impl fmt::Debug for AuthorizationRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthorizationRequest")
            .field("state", &"[REDACTED]")
            .field("url", &"[REDACTED]")
            .finish()
    }
}

impl Drop for AuthorizationRequest {
    fn drop(&mut self) {
        clear_string(&mut self.state);
    }
}

/// In-memory-only OAuth access token for `youtube.readonly`.
/// Never serialized, persisted, logged, or exposed to the WebView.
/// Any `refresh_token` in the upstream response is ignored and discarded.
pub struct AccessToken {
    value: String,
    expires_at: Instant,
}

impl AccessToken {
    pub fn from_token_response(body: &str, now: Instant) -> Result<Self, AuthError> {
        let json: Value = serde_json::from_str(body).map_err(|_| AuthError::InvalidResponse)?;
        let token_type = json["token_type"].as_str().unwrap_or_default();
        if !token_type.eq_ignore_ascii_case("bearer") {
            return Err(AuthError::InvalidResponse);
        }
        let scope = json["scope"].as_str().ok_or(AuthError::InvalidScope)?;
        if !has_exact_readonly_scope(scope) {
            return Err(AuthError::InvalidScope);
        }
        let expires_in = json["expires_in"]
            .as_u64()
            .filter(|&seconds| seconds > 0 && seconds <= 86_400)
            .ok_or(AuthError::InvalidResponse)?;
        let access_token = json["access_token"]
            .as_str()
            .filter(|token| !token.is_empty())
            .ok_or(AuthError::InvalidResponse)?
            .to_owned();
        let expires_at = now
            .checked_add(Duration::from_secs(expires_in))
            .ok_or(AuthError::InvalidResponse)?;
        // Intentionally ignore `refresh_token` if present (D14).
        Ok(Self {
            value: access_token,
            expires_at,
        })
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        now >= self.expires_at
    }

    pub fn bearer_header_value(&self, now: Instant) -> Result<String, AuthError> {
        if self.is_expired(now) {
            return Err(AuthError::Expired);
        }
        Ok(format!("Bearer {}", self.value))
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessToken")
            .field("value", &"[REDACTED]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

impl Drop for AccessToken {
    fn drop(&mut self) {
        clear_string(&mut self.value);
    }
}

pub fn has_exact_readonly_scope(scope: &str) -> bool {
    let mut scopes = scope.split_whitespace();
    scopes.next() == Some(YOUTUBE_READONLY_SCOPE) && scopes.next().is_none()
}

/// Holds the current in-memory session token and a monotonically increasing
/// generation number so callers can drop late responses after sign-out or
/// account switch.
#[derive(Default)]
pub struct SessionStore {
    generation: u64,
    token: Option<AccessToken>,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn set_token(&mut self, token: AccessToken) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.token = Some(token);
        self.generation
    }

    pub fn clear(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.token = None;
        self.generation
    }

    pub fn active_token(&mut self, now: Instant) -> Result<&AccessToken, AuthError> {
        if self
            .token
            .as_ref()
            .is_some_and(|token| token.is_expired(now))
        {
            self.clear();
            return Err(AuthError::Expired);
        }
        self.token.as_ref().ok_or(AuthError::SignedOut)
    }

    pub fn is_generation_current(&self, generation: u64) -> bool {
        self.generation == generation && self.token.is_some()
    }
}

impl fmt::Debug for SessionStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionStore")
            .field("generation", &self.generation)
            .field("signed_in", &self.token.is_some())
            .finish()
    }
}

pub struct LoopbackCallback {
    listener: TcpListener,
    redirect_uri: String,
    cancel: Arc<AtomicBool>,
    consumed: bool,
}

impl LoopbackCallback {
    pub fn bind() -> Result<Self, AuthError> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| AuthError::Io)?;
        listener.set_nonblocking(true).map_err(|_| AuthError::Io)?;
        let port = listener.local_addr().map_err(|_| AuthError::Io)?.port();
        Ok(Self {
            listener,
            redirect_uri: format!("http://127.0.0.1:{port}{CALLBACK_PATH}"),
            cancel: Arc::new(AtomicBool::new(false)),
            consumed: false,
        })
    }

    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    /// Waits for a single valid callback carrying `expected_state`, then stops
    /// listening regardless of success, error, cancellation, or timeout.
    pub fn wait_for_code(
        mut self,
        expected_state: &str,
        timeout: Duration,
    ) -> Result<String, AuthError> {
        if self.consumed {
            return Err(AuthError::Replay);
        }
        self.consumed = true;
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(AuthError::InvalidResponse)?;
        loop {
            if self.cancel.load(Ordering::Acquire) {
                return Err(AuthError::Canceled);
            }
            if Instant::now() >= deadline {
                return Err(AuthError::Expired);
            }
            match self.listener.accept() {
                Ok((stream, _)) => {
                    return handle_callback(stream, expected_state);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(15));
                }
                Err(_) => return Err(AuthError::Io),
            }
        }
    }
}

fn handle_callback(mut stream: TcpStream, expected_state: &str) -> Result<String, AuthError> {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|_| AuthError::Io)?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    let read = (&mut reader)
        .take(MAX_REQUEST_LINE_BYTES as u64 + 1)
        .read_line(&mut line)
        .map_err(|_| AuthError::Io)?;
    // Drain request headers (capped) so Windows closes cleanly without TCP RST.
    let mut header = String::new();
    for _ in 0..32 {
        header.clear();
        match (&mut reader).take(1024).read_line(&mut header) {
            Ok(0) | Err(_) => break,
            Ok(_) if header == "\r\n" || header == "\n" => break,
            Ok(_) => {}
        }
    }
    drop(reader);
    if read == 0 || line.len() > MAX_REQUEST_LINE_BYTES {
        respond(&mut stream, "400 Bad Request", "Requête invalide.");
        return Err(AuthError::InvalidResponse);
    }
    let parts: Vec<&str> = line.split_whitespace().collect();
    let ["GET", target, "HTTP/1.1" | "HTTP/1.0"] = parts.as_slice() else {
        respond(&mut stream, "400 Bad Request", "Requête invalide.");
        return Err(AuthError::InvalidResponse);
    };
    if !target.starts_with('/') {
        respond(&mut stream, "400 Bad Request", "Requête invalide.");
        return Err(AuthError::InvalidResponse);
    }
    let parsed =
        Url::parse(&format!("http://127.0.0.1{target}")).map_err(|_| AuthError::InvalidResponse)?;
    if parsed.path() != CALLBACK_PATH {
        respond(&mut stream, "404 Not Found", "Chemin non reconnu.");
        return Err(AuthError::InvalidResponse);
    }

    let mut state = None;
    let mut code = None;
    let mut error = None;
    for (key, value) in parsed.query_pairs() {
        match key.as_ref() {
            "state" if state.is_none() => state = Some(value.into_owned()),
            "code" if code.is_none() => code = Some(value.into_owned()),
            "error" if error.is_none() => error = Some(value.into_owned()),
            "state" | "code" | "error" => {
                respond(&mut stream, "400 Bad Request", "Paramètre dupliqué.");
                return Err(AuthError::InvalidResponse);
            }
            _ => {}
        }
    }

    let received_state = state.as_deref().unwrap_or_default();
    if !constant_time_eq(received_state.as_bytes(), expected_state.as_bytes()) {
        respond(
            &mut stream,
            "400 Bad Request",
            "Autorisation refusée (état invalide). Vous pouvez fermer cet onglet.",
        );
        return Err(AuthError::InvalidState);
    }

    if let Some(err) = error {
        respond(
            &mut stream,
            "200 OK",
            "Autorisation annulée. Vous pouvez fermer cet onglet.",
        );
        return if err == "access_denied" {
            Err(AuthError::AccessDenied)
        } else {
            Err(AuthError::InvalidResponse)
        };
    }

    let Some(code) = code.filter(|value| !value.is_empty()) else {
        respond(
            &mut stream,
            "400 Bad Request",
            "Code d’autorisation manquant. Vous pouvez fermer cet onglet.",
        );
        return Err(AuthError::InvalidResponse);
    };

    respond(
        &mut stream,
        "200 OK",
        "Autorisation reçue. Vous pouvez fermer cet onglet et revenir dans RMusic.",
    );
    Ok(code)
}

fn respond(stream: &mut TcpStream, status: &str, message: &str) {
    let body = format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>RMusic</title></head><body><p>{message}</p></body></html>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn clear_string(secret: &mut String) {
    // SAFETY: filling the owned Vec<u8> with ASCII 0 preserves valid UTF-8.
    unsafe {
        for byte in secret.as_bytes_mut() {
            std::ptr::write_volatile(byte, 0);
        }
    }
    std::sync::atomic::compiler_fence(Ordering::SeqCst);
    secret.clear();
}
