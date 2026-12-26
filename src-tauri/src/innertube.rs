//! Résolution anonyme des flux audio publics de YouTube (D24).
//!
//! Module volontairement isolé : c'est la partie la plus fragile de la lecture,
//! YouTube pouvant changer son service sans préavis. Aucun compte, cookie ni
//! jeton OAuth n'est utilisé. Les adresses de flux restent dans le processus
//! Rust : ni IPC, ni journal, ni disque.
//!
//! Un refus de YouTube (contrôle anti-robot, DRM, Premium, âge) est rapporté
//! tel quel et n'est jamais contourné.

use reqwest::{
    blocking::{Client, Response},
    header::{CONTENT_TYPE, LOCATION, RANGE, USER_AGENT},
};
use serde_json::{json, Value};
use std::{
    fmt,
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

const PLAYER_ENDPOINT: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const CLIENT_NAME: &str = "VISIONOS";
const CLIENT_ID: &str = "101";
const CLIENT_VERSION: &str = "1.02";
const CLIENT_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const MAX_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_VISITOR_CHARS: usize = 2_048;
const MAX_TEXT_CHARS: usize = 512;
const MAX_STREAM_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const RANGE_TIMEOUT: Duration = Duration::from_secs(12);
/// Renvois suivis au plus entre serveurs audio pour une même plage.
const MAX_REDIRECTS: usize = 3;
/// Marge avant l'expiration annoncée d'une adresse de flux.
const EXPIRY_MARGIN_SECS: u64 = 60;
/// Formats audio acceptés : AAC 128 kbit/s, puis Opus, puis AAC réduit.
const ITAGS: [u64; 5] = [140, 251, 250, 249, 139];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamError {
    Invalid,
    Offline,
    Unavailable,
    /// YouTube demande une connexion ou une vérification anti-robot.
    Blocked,
    Player,
}

impl StreamError {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::Offline => "offline",
            Self::Unavailable => "unavailable",
            Self::Blocked => "blocked",
            Self::Player => "player",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ResolvedStream {
    url: Url,
    itag: u64,
    expires_at: u64,
    pub content_length: u64,
    pub duration_ms: u64,
    pub title: String,
    pub artist: String,
    /// Extension servant d'indice au démultiplexeur.
    pub extension: &'static str,
}

/// L'adresse signée ne doit jamais apparaître dans un message de débogage.
impl fmt::Debug for ResolvedStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedStream")
            .field("itag", &self.itag)
            .field("content_length", &self.content_length)
            .field("duration_ms", &self.duration_ms)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct InnertubeClient {
    http: Client,
    /// Identifiant de visite anonyme émis par YouTube, gardé en mémoire seulement.
    visitor: Arc<Mutex<Option<String>>>,
}

impl InnertubeClient {
    pub fn new() -> Result<Self, StreamError> {
        let http = crate::https::client_builder()
            .build()
            .map_err(|_| StreamError::Player)?;
        Ok(Self {
            http,
            visitor: Arc::default(),
        })
    }

    pub fn resolve(&self, video_id: &str) -> Result<ResolvedStream, StreamError> {
        if !crate::player::valid_id(video_id) {
            return Err(StreamError::Invalid);
        }
        let known = self.visitor();
        let result = parse_player(
            &self.request_player(video_id, known.as_deref())?,
            video_id,
            None,
        );
        // La toute première réponse ouvre la visite anonyme. Si elle a été refusée
        // faute de visite, une seule nouvelle demande est faite avec celle-ci.
        if known.is_none() && result == Err(StreamError::Blocked) {
            if let Some(visitor) = self.visitor() {
                return parse_player(
                    &self.request_player(video_id, Some(&visitor))?,
                    video_id,
                    None,
                );
            }
        }
        result
    }

    /// Renouvelle une adresse expirée, en conservant exactement le même fichier.
    fn renew(
        &self,
        video_id: &str,
        previous: &ResolvedStream,
    ) -> Result<ResolvedStream, StreamError> {
        let renewed = parse_player(
            &self.request_player(video_id, self.visitor().as_deref())?,
            video_id,
            Some(previous.itag),
        )?;
        if renewed.content_length != previous.content_length {
            return Err(StreamError::Player);
        }
        Ok(renewed)
    }

    fn visitor(&self) -> Option<String> {
        self.visitor.lock().ok().and_then(|value| value.clone())
    }

    fn request_player(&self, video_id: &str, visitor: Option<&str>) -> Result<Value, StreamError> {
        let mut client = json!({
            "clientName": CLIENT_NAME,
            "clientVersion": CLIENT_VERSION,
            "deviceMake": "Apple",
            "deviceModel": "RealityDevice17,1",
            "osName": "visionOS",
            "osVersion": "26.5.23O471",
            "hl": "fr",
        });
        if let Some(visitor) = visitor {
            client["visitorData"] = json!(visitor);
        }
        let mut request = self
            .http
            .post(PLAYER_ENDPOINT)
            .header(CONTENT_TYPE, "application/json")
            .header(USER_AGENT, CLIENT_USER_AGENT)
            .header("X-Youtube-Client-Name", CLIENT_ID)
            .header("X-Youtube-Client-Version", CLIENT_VERSION);
        if let Some(visitor) = visitor {
            request = request.header("X-Goog-Visitor-Id", visitor);
        }
        let body = json!({ "context": { "client": client }, "videoId": video_id });
        let response = request
            .body(body.to_string())
            .send()
            .map_err(|_| StreamError::Offline)?;
        match response.status().as_u16() {
            200 => {}
            403 | 429 => return Err(StreamError::Blocked),
            500..=599 => return Err(StreamError::Offline),
            _ => return Err(StreamError::Player),
        }
        let bytes = read_bounded(response, MAX_RESPONSE_BYTES)?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| StreamError::Player)?;
        if let Some(issued) = value["responseContext"]["visitorData"]
            .as_str()
            .filter(|v| valid_visitor(v))
        {
            if let Ok(mut current) = self.visitor.lock() {
                current.get_or_insert_with(|| issued.to_owned());
            }
        }
        Ok(value)
    }
}

/// Lit des plages d'octets d'un flux résolu.
pub trait RangeFetcher: Send + Sync {
    fn len(&self) -> u64;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Retourne exactement les octets `start..=end`.
    fn fetch(&self, start: u64, end: u64) -> Result<Vec<u8>, StreamError>;
}

pub struct TrackFetcher {
    client: InnertubeClient,
    video_id: String,
    stream: Mutex<ResolvedStream>,
    len: u64,
}

impl TrackFetcher {
    pub fn new(client: InnertubeClient, video_id: &str, stream: ResolvedStream) -> Self {
        Self {
            client,
            video_id: video_id.to_owned(),
            len: stream.content_length,
            stream: Mutex::new(stream),
        }
    }

    fn renew(&self, rejected: &ResolvedStream) -> Result<ResolvedStream, StreamError> {
        let mut current = self.stream.lock().map_err(|_| StreamError::Player)?;
        // Un autre fil a pu renouveler l'adresse entre-temps.
        if current.url == rejected.url {
            *current = self.client.renew(&self.video_id, rejected)?;
        }
        Ok(current.clone())
    }

    fn get(&self, stream: &ResolvedStream, start: u64, end: u64) -> Result<Response, StreamError> {
        let mut url = stream.url.clone();
        for _ in 0..=MAX_REDIRECTS {
            let response = self
                .client
                .http
                .get(url.clone())
                .header(USER_AGENT, CLIENT_USER_AGENT)
                .header(RANGE, format!("bytes={start}-{end}"))
                .timeout(RANGE_TIMEOUT)
                .send()
                .map_err(|_| StreamError::Offline)?;
            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                return Ok(response);
            }
            let location = response.headers().get(LOCATION);
            url = redirect_target(&url, location.and_then(|value| value.to_str().ok()))?;
        }
        Err(StreamError::Player)
    }
}

impl RangeFetcher for TrackFetcher {
    fn len(&self) -> u64 {
        self.len
    }

    fn fetch(&self, start: u64, end: u64) -> Result<Vec<u8>, StreamError> {
        let mut stream = self.stream.lock().map_err(|_| StreamError::Player)?.clone();
        let mut renewed = false;
        if stream.expires_at <= unix_now() + EXPIRY_MARGIN_SECS {
            stream = self.renew(&stream)?;
            renewed = true;
        }
        let mut response = self.get(&stream, start, end)?;
        // Une adresse refusée est renouvelée une seule fois par plage.
        if matches!(response.status().as_u16(), 403 | 410) && !renewed {
            stream = self.renew(&stream)?;
            response = self.get(&stream, start, end)?;
        }
        match response.status().as_u16() {
            206 => {}
            403 | 410 | 429 => return Err(StreamError::Blocked),
            500..=599 => return Err(StreamError::Offline),
            _ => return Err(StreamError::Player),
        }
        let expected = end - start + 1;
        let bytes = read_bounded(response, expected)?;
        if bytes.len() as u64 != expected {
            return Err(StreamError::Offline);
        }
        Ok(bytes)
    }
}

pub(crate) fn read_bounded(reader: impl Read, max: u64) -> Result<Vec<u8>, StreamError> {
    let mut bytes = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| StreamError::Offline)?;
    if bytes.len() as u64 > max {
        return Err(StreamError::Player);
    }
    Ok(bytes)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn valid_visitor(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_VISITOR_CHARS
        && value.bytes().all(|byte| byte.is_ascii_graphic())
}

pub fn is_allowed_stream_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && url.path() == "/videoplayback"
        && url
            .host_str()
            .is_some_and(|host| host.ends_with(".googlevideo.com"))
}

/// Un serveur audio saturé renvoie vers un autre : seule une adresse qui passe
/// le même contrôle que l'adresse d'origine est suivie.
fn redirect_target(from: &Url, location: Option<&str>) -> Result<Url, StreamError> {
    location
        .and_then(|value| from.join(value).ok())
        .filter(is_allowed_stream_url)
        .ok_or(StreamError::Player)
}

fn number(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

pub(crate) fn text(value: &Value) -> String {
    value
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT_CHARS)
        .collect()
}

fn parse_player(
    value: &Value,
    video_id: &str,
    wanted_itag: Option<u64>,
) -> Result<ResolvedStream, StreamError> {
    match value["playabilityStatus"]["status"].as_str() {
        Some("OK") => {}
        Some("LOGIN_REQUIRED") => return Err(StreamError::Blocked),
        Some(_) => return Err(StreamError::Unavailable),
        None => return Err(StreamError::Player),
    }
    let details = &value["videoDetails"];
    if details["videoId"].as_str() != Some(video_id) {
        return Err(StreamError::Player);
    }
    if details["isLive"].as_bool() == Some(true) {
        return Err(StreamError::Unavailable);
    }
    let formats = value["streamingData"]["adaptiveFormats"]
        .as_array()
        .ok_or(StreamError::Unavailable)?;
    let candidates = match &wanted_itag {
        Some(itag) => std::slice::from_ref(itag),
        None => &ITAGS[..],
    };
    let (format, url, itag, content_length) = candidates
        .iter()
        .find_map(|&itag| {
            formats.iter().find_map(|format| {
                if format["itag"].as_u64() != Some(itag)
                    || format["isDrc"].as_bool() == Some(true)
                    || format["audioTrack"]["audioIsDefault"].as_bool() == Some(false)
                    // Un format protégé n'est jamais lu.
                    || format.get("drmFamilies").is_some()
                {
                    return None;
                }
                let url = Url::parse(format["url"].as_str()?).ok()?;
                let length = number(&format["contentLength"])?;
                (is_allowed_stream_url(&url) && (1..=MAX_STREAM_BYTES).contains(&length))
                    .then_some((format, url, itag, length))
            })
        })
        .ok_or(StreamError::Unavailable)?;
    let expires_at = url
        .query_pairs()
        .find(|(key, _)| key == "expire")
        .and_then(|(_, value)| value.parse().ok())
        .ok_or(StreamError::Player)?;
    let duration_ms = number(&format["approxDurationMs"])
        .or_else(|| number(&details["lengthSeconds"]).map(|secs| secs.saturating_mul(1_000)))
        .unwrap_or(0);
    let author = text(&details["author"]);
    Ok(ResolvedStream {
        url,
        itag,
        expires_at,
        content_length,
        duration_ms,
        title: text(&details["title"]),
        artist: author
            .strip_suffix(" - Topic")
            .map_or(author.clone(), str::to_owned),
        extension: if matches!(itag, 139 | 140) {
            "m4a"
        } else {
            "webm"
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghijk";
    const URL: &str = "https://rr1---sn-test.googlevideo.com/videoplayback?expire=4102444800&sig=s";

    fn playable(formats: Value) -> Value {
        json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": { "videoId": ID, "title": "Titre\n", "author": "Artiste - Topic" },
            "streamingData": { "adaptiveFormats": formats },
        })
    }

    fn format(itag: u64, url: &str) -> Value {
        json!({ "itag": itag, "url": url, "contentLength": "1000", "approxDurationMs": "2500" })
    }

    #[test]
    fn picks_preferred_audio_and_cleans_metadata() {
        let value = playable(json!([format(251, URL), format(140, URL), format(18, URL)]));
        let stream = parse_player(&value, ID, None).unwrap();
        assert_eq!((stream.itag, stream.extension), (140, "m4a"));
        assert_eq!((stream.content_length, stream.duration_ms), (1000, 2500));
        assert_eq!(
            (stream.title.as_str(), stream.artist.as_str()),
            ("Titre", "Artiste")
        );
        assert_eq!(parse_player(&value, ID, Some(251)).unwrap().itag, 251);
        assert!(!format!("{stream:?}").contains("googlevideo"));
    }

    #[test]
    fn refusals_are_reported_and_never_bypassed() {
        for (status, expected) in [
            ("LOGIN_REQUIRED", StreamError::Blocked),
            ("UNPLAYABLE", StreamError::Unavailable),
            ("ERROR", StreamError::Unavailable),
        ] {
            let value = json!({ "playabilityStatus": { "status": status } });
            assert_eq!(parse_player(&value, ID, None), Err(expected));
        }
        assert_eq!(parse_player(&json!({}), ID, None), Err(StreamError::Player));
    }

    #[test]
    fn follows_redirects_only_between_audio_servers() {
        let from = Url::parse(URL).unwrap();
        let other = "https://rr5---sn-other.googlevideo.com/videoplayback?expire=1";
        assert_eq!(redirect_target(&from, Some(other)).unwrap().as_str(), other);
        for refused in [
            None,
            Some("https://evil.example/videoplayback?expire=1"),
            Some("http://rr5---sn-other.googlevideo.com/videoplayback?expire=1"),
            Some("https://rr5---sn-other.googlevideo.com/autre"),
            Some("//evil.example/videoplayback"),
        ] {
            assert_eq!(redirect_target(&from, refused), Err(StreamError::Player));
        }
    }

    #[test]
    fn rejects_protected_ciphered_foreign_and_mismatched_streams() {
        let mut protected = format(140, URL);
        protected["drmFamilies"] = json!(["WIDEVINE"]);
        let ciphered =
            json!({ "itag": 140, "signatureCipher": "s=x&url=y", "contentLength": "10" });
        for candidate in [
            protected,
            ciphered,
            format(140, "https://evil.example/videoplayback?expire=1"),
            format(
                140,
                "https://googlevideo.com.evil.example/videoplayback?expire=1",
            ),
            format(140, "http://a.googlevideo.com/videoplayback?expire=1"),
        ] {
            assert_eq!(
                parse_player(&playable(json!([candidate])), ID, None),
                Err(StreamError::Unavailable)
            );
        }
        assert_eq!(
            parse_player(&playable(json!([format(140, URL)])), "ZZZZZZZZZZZ", None),
            Err(StreamError::Player)
        );
    }
}
