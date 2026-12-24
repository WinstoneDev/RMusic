use crate::{
    auth::{
        clear_bytes, clear_string, generate_state, AccessToken, AuthError, AuthorizationRequest,
        LoopbackCallback, PkceChallenge,
    },
    https::{client_builder, REQUEST_TIMEOUT},
    platform,
};
use std::{
    fs::File,
    io::Read,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use url::Url;

const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_TOKEN_RESPONSE: u64 = 32 * 1024;
const MAX_CREDENTIALS_BYTES: u64 = 16 * 1024;

#[derive(serde::Deserialize)]
pub(crate) struct DesktopCredentials {
    client_id: String,
    client_secret: Option<String>,
}

impl DesktopCredentials {
    pub(crate) fn load() -> Option<Self> {
        if !cfg!(windows) {
            return None;
        }
        let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("RMusic")
            .join("oauth-desktop.json");
        Self::read_config(File::open(path).ok()?)
    }

    fn read_config(source: impl Read) -> Option<Self> {
        #[derive(serde::Deserialize)]
        struct DesktopConfig {
            installed: DesktopCredentials,
        }
        let mut body = String::new();
        let result = source
            .take(MAX_CREDENTIALS_BYTES + 1)
            .read_to_string(&mut body);
        let config = match result {
            Ok(_) if body.len() as u64 <= MAX_CREDENTIALS_BYTES => {
                serde_json::from_str::<DesktopConfig>(&body).ok()
            }
            _ => None,
        };
        clear_string(&mut body);
        let credentials = config?.installed;
        if !credentials
            .client_id
            .ends_with(".apps.googleusercontent.com")
            || !credentials
                .client_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'))
        {
            return None;
        }
        Some(credentials)
    }

    fn token_form(&self, code: &str, redirect_uri: &str, pkce: &PkceChallenge) -> String {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        form.append_pair("grant_type", "authorization_code")
            .append_pair("client_id", &self.client_id)
            .append_pair("code", code)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("code_verifier", pkce.verifier());
        if let Some(secret) = self
            .client_secret
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            form.append_pair("client_secret", secret);
        }
        form.finish()
    }
    fn refresh_form(&self, refresh_token: &str) -> String {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        form.append_pair("grant_type", "refresh_token")
            .append_pair("client_id", &self.client_id)
            .append_pair("refresh_token", refresh_token);
        if let Some(secret) = self
            .client_secret
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            form.append_pair("client_secret", secret);
        }
        form.finish()
    }
}

impl Drop for DesktopCredentials {
    fn drop(&mut self) {
        if let Some(secret) = &mut self.client_secret {
            clear_string(secret);
        }
    }
}

pub(crate) fn authorize(
    credentials: DesktopCredentials,
    cancel: Arc<AtomicBool>,
) -> Result<AccessToken, AuthError> {
    let callback = LoopbackCallback::bind_with_cancel(cancel.clone())?;
    let redirect_uri = callback.redirect_uri().to_owned();
    let pkce = PkceChallenge::generate()?;
    let auth = AuthorizationRequest::build_persistent(
        &credentials.client_id,
        &redirect_uri,
        &pkce,
        generate_state()?,
    )?;
    if cancel.load(Ordering::Acquire) {
        return Err(AuthError::Canceled);
    }
    platform::open_system_browser(&auth.url)?;
    let mut code = callback.wait_for_code(auth.state(), CALLBACK_TIMEOUT)?;
    let form = credentials.token_form(&code, &redirect_uri, &pkce);
    clear_string(&mut code);
    if cancel.load(Ordering::Acquire) {
        return Err(AuthError::Canceled);
    }
    exchange(form, true)
}

pub(crate) fn refresh(
    credentials: DesktopCredentials,
    refresh_token: &str,
) -> Result<AccessToken, AuthError> {
    let form = credentials.refresh_form(refresh_token);
    exchange(form, true)
}

fn build_token_request(
    client: &reqwest::blocking::Client,
    form: String,
) -> Result<reqwest::blocking::Request, AuthError> {
    client
        .post(Url::parse(TOKEN_ENDPOINT).expect("fixed OAuth endpoint"))
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .timeout(REQUEST_TIMEOUT)
        .body(form)
        .build()
        .map_err(|_| AuthError::Io)
}

fn exchange(form: String, persistent: bool) -> Result<AccessToken, AuthError> {
    let client = client_builder().build().map_err(|_| AuthError::Io)?;
    let request = build_token_request(&client, form)?;
    let now = Instant::now();
    let response = client.execute(request).map_err(|_| AuthError::Io)?;
    if !response.status().is_success() {
        return Err(AuthError::InvalidResponse);
    }
    let mut body = Vec::new();
    let result = response.take(MAX_TOKEN_RESPONSE + 1).read_to_end(&mut body);
    let token = match result {
        Ok(_) if body.len() as u64 <= MAX_TOKEN_RESPONSE => std::str::from_utf8(&body)
            .map_err(|_| AuthError::InvalidResponse)
            .and_then(|value| {
                if persistent {
                    AccessToken::from_token_response_persistent(value, now)
                } else {
                    AccessToken::from_token_response(value, now)
                }
            }),
        Ok(_) => Err(AuthError::InvalidResponse),
        Err(_) => Err(AuthError::Io),
    };
    clear_bytes(&mut body);
    token
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_desktop_config_is_accepted() {
        let desktop = br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com"}}"#;
        let web = br#"{"web":{"client_id":"fixture.apps.googleusercontent.com"}}"#;
        let invalid = br#"{"installed":{"client_id":"example.invalid"}}"#;
        assert!(DesktopCredentials::read_config(&desktop[..]).is_some());
        assert!(DesktopCredentials::read_config(&web[..]).is_none());
        assert!(DesktopCredentials::read_config(&invalid[..]).is_none());
    }

    #[test]
    fn exchange_form_contains_only_required_fields_and_optional_desktop_secret() {
        let pkce = PkceChallenge::from_verifier("test-verifier".to_owned());
        let mut credentials = DesktopCredentials {
            client_id: "fixture".to_owned(),
            client_secret: None,
        };
        let redirect = "http://127.0.0.1:12345/callback";
        let form = credentials.token_form("code+&", redirect, &pkce);
        let pairs: Vec<_> = url::form_urlencoded::parse(form.as_bytes()).collect();
        assert_eq!(
            pairs,
            [
                ("grant_type".into(), "authorization_code".into()),
                ("client_id".into(), "fixture".into()),
                ("code".into(), "code+&".into()),
                ("redirect_uri".into(), redirect.into()),
                ("code_verifier".into(), "test-verifier".into()),
            ]
        );
        credentials.client_secret = Some("fixture-secret".to_owned());
        let form = credentials.token_form("code", redirect, &pkce);
        assert!(url::form_urlencoded::parse(form.as_bytes())
            .any(|(key, value)| key == "client_secret" && value == "fixture-secret"));
    }

    #[test]
    fn refresh_form_and_persistent_token_capture_refresh_token() {
        let credentials = DesktopCredentials {
            client_id: "fixture".to_owned(),
            client_secret: Some("sec".to_owned()),
        };
        let form = credentials.refresh_form("rtok_123");
        let pairs: Vec<_> = url::form_urlencoded::parse(form.as_bytes()).collect();
        assert!(pairs.contains(&("grant_type".into(), "refresh_token".into())));
        assert!(pairs.contains(&("refresh_token".into(), "rtok_123".into())));
        assert!(pairs.contains(&("client_secret".into(), "sec".into())));

        let body = format!(
            r#"{{"access_token":"atok","token_type":"Bearer","expires_in":3600,"scope":"{}","refresh_token":"rtok_123"}}"#,
            crate::auth::YOUTUBE_FORCE_SSL_SCOPE
        );
        let tok = AccessToken::from_token_response_persistent(&body, Instant::now()).unwrap();
        assert!(tok.can_write_ratings());
        assert_eq!(tok.refresh_token(), Some("rtok_123"));
        assert!(!format!("{tok:?}").contains("rtok_123"));
        assert!(!format!("{tok:?}").contains("atok"));
    }

    #[test]
    fn token_exchange_request_sets_explicit_timeout() {
        let client = client_builder().build().unwrap();
        let request = build_token_request(&client, "grant_type=authorization_code".to_owned())
            .expect("build OAuth token request");
        assert_eq!(request.method(), reqwest::Method::POST);
        assert_eq!(request.url().as_str(), TOKEN_ENDPOINT);
        assert_eq!(request.timeout(), Some(&REQUEST_TIMEOUT));
        assert_eq!(
            request
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/x-www-form-urlencoded")
        );
    }
}
