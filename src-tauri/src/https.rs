use crate::api::{ApiError, HttpResponse, HttpTransport};
use base64::Engine as _;
use reqwest::{
    blocking::{Client, ClientBuilder, Request},
    header::{HeaderValue, AUTHORIZATION},
    redirect::Policy,
};
use std::{
    io::Read,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
use url::Url;

const MAX_BODY_BYTES: u64 = 2 * 1024 * 1024;
const MAX_THUMBNAIL_BYTES: u64 = 160 * 1024;
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const THUMBNAIL_TIMEOUT: Duration = Duration::from_secs(5);
const THUMBNAIL_WORKERS: usize = 6;

/// Construct and use this blocking transport on a worker thread.
pub struct YoutubeHttpsTransport {
    client: Client,
}

impl YoutubeHttpsTransport {
    pub fn new() -> Result<Self, ApiError> {
        let client = client_builder().build().map_err(|_| ApiError::Internal)?;
        Ok(Self { client })
    }

    fn request(&self, url: &Url, bearer_header: &str) -> Result<Request, ApiError> {
        validate_destination(url)?;
        let mut authorization =
            HeaderValue::from_str(bearer_header).map_err(|_| ApiError::Invalid)?;
        authorization.set_sensitive(true);
        self.client
            .get(url.clone())
            .header(AUTHORIZATION, authorization)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|_| ApiError::Internal)
    }

    pub fn post_rate(&self, url: &Url, bearer_header: &str) -> Result<HttpResponse, ApiError> {
        self.execute(self.rate_request(url, bearer_header)?)
    }

    fn rate_request(&self, url: &Url, bearer_header: &str) -> Result<Request, ApiError> {
        validate_rate_destination(url)?;
        let mut authorization =
            HeaderValue::from_str(bearer_header).map_err(|_| ApiError::Invalid)?;
        authorization.set_sensitive(true);
        self.client
            .post(url.clone())
            .header(AUTHORIZATION, authorization)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|_| ApiError::Internal)
    }

    fn execute(&self, request: Request) -> Result<HttpResponse, ApiError> {
        let response = self
            .client
            .execute(request)
            .map_err(|_| ApiError::Offline)?;
        let status = response.status();
        if status.is_redirection() {
            return Err(ApiError::Internal);
        }
        Ok(HttpResponse {
            status: status.as_u16(),
            body: if status.is_success() || status.as_u16() == 403 {
                read_body(response)?
            } else {
                String::new()
            },
        })
    }
}

impl HttpTransport for YoutubeHttpsTransport {
    fn get(&self, url: &Url, bearer_header: &str) -> Result<HttpResponse, ApiError> {
        self.execute(self.request(url, bearer_header)?)
    }
}

pub(crate) fn client_builder() -> ClientBuilder {
    Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .referer(false)
        .no_proxy()
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(5))
        .timeout(REQUEST_TIMEOUT)
}

fn read_body(reader: impl Read) -> Result<String, ApiError> {
    let mut body = Vec::new();
    reader
        .take(MAX_BODY_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|_| ApiError::Offline)?;
    if body.len() as u64 > MAX_BODY_BYTES {
        return Err(ApiError::Internal);
    }
    String::from_utf8(body).map_err(|_| ApiError::Internal)
}

pub(crate) fn is_allowed_thumbnail_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && matches!(
            url.host_str(),
            Some("i.ytimg.com" | "i9.ytimg.com" | "yt3.ggpht.com" | "lh3.googleusercontent.com")
        )
}

/// Fetches small official YouTube/Google thumbnails into safe `data:` URIs.
/// Never sends Authorization headers or cookies, refuses redirects, and verifies
/// image magic bytes so the Studio CSP (`img-src 'self' data:`) stays untouched.
pub struct ThumbnailFetcher {
    client: Client,
}

impl ThumbnailFetcher {
    pub fn new() -> Option<Self> {
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .referer(false)
            .no_proxy()
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(3))
            .timeout(THUMBNAIL_TIMEOUT)
            .build()
            .ok()?;
        Some(Self { client })
    }

    pub fn fetch_data_url(&self, raw_url: &str) -> Option<String> {
        let url = Url::parse(raw_url).ok()?;
        if !is_allowed_thumbnail_url(&url) {
            return None;
        }
        let response = self
            .client
            .get(url)
            .timeout(THUMBNAIL_TIMEOUT)
            .send()
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        let mut bytes = Vec::new();
        response
            .take(MAX_THUMBNAIL_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_THUMBNAIL_BYTES {
            return None;
        }
        let mime = sniff_image_mime(&bytes)?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Some(format!("data:{mime};base64,{encoded}"))
    }

    pub fn fetch_batch(&self, urls: &[String]) -> Vec<(String, String)> {
        if urls.is_empty() {
            return Vec::new();
        }
        let next = AtomicUsize::new(0);
        let workers = THUMBNAIL_WORKERS.min(urls.len());
        let mut collected = Vec::new();
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut local = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            let Some(url) = urls.get(idx) else {
                                break;
                            };
                            if let Some(data_url) = self.fetch_data_url(url) {
                                local.push((url.clone(), data_url));
                            }
                        }
                        local
                    })
                })
                .collect();
            for handle in handles {
                if let Ok(local) = handle.join() {
                    collected.extend(local);
                }
            }
        });
        collected
    }
}

fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn validate_rate_destination(url: &Url) -> Result<(), ApiError> {
    if url.scheme() != "https"
        || url.host_str() != Some("www.googleapis.com")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.path() != "/youtube/v3/videos/rate"
    {
        return Err(ApiError::Invalid);
    }
    let mut has_valid_id = false;
    let mut has_valid_rating = false;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "id" if crate::youtube_ratings::is_valid_video_id(&v) => has_valid_id = true,
            "rating" if matches!(v.as_ref(), "like" | "none") => has_valid_rating = true,
            _ => return Err(ApiError::Invalid),
        }
    }
    if has_valid_id && has_valid_rating {
        Ok(())
    } else {
        Err(ApiError::Invalid)
    }
}

fn validate_destination(url: &Url) -> Result<(), ApiError> {
    if url.scheme() != "https"
        || url.host_str() != Some("www.googleapis.com")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || !matches!(
            url.path(),
            "/youtube/v3/search"
                | "/youtube/v3/playlists"
                | "/youtube/v3/playlistItems"
                | "/youtube/v3/videos"
                | "/youtube/v3/videos/getRating"
                | "/youtube/v3/subscriptions"
        )
    {
        return Err(ApiError::Invalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
        time::Instant,
    };

    #[test]
    fn rate_destination_allows_only_like_and_none() {
        let ok_like = Url::parse(
            "https://www.googleapis.com/youtube/v3/videos/rate?id=dQw4w9WgXcQ&rating=like",
        )
        .unwrap();
        let ok_none = Url::parse(
            "https://www.googleapis.com/youtube/v3/videos/rate?id=dQw4w9WgXcQ&rating=none",
        )
        .unwrap();
        let bad_dislike = Url::parse(
            "https://www.googleapis.com/youtube/v3/videos/rate?id=dQw4w9WgXcQ&rating=dislike",
        )
        .unwrap();
        let bad_path =
            Url::parse("https://www.googleapis.com/youtube/v3/search?id=dQw4w9WgXcQ&rating=like")
                .unwrap();
        assert!(validate_rate_destination(&ok_like).is_ok());
        assert!(validate_rate_destination(&ok_none).is_ok());
        assert_eq!(
            validate_rate_destination(&bad_dislike),
            Err(ApiError::Invalid)
        );
        assert_eq!(validate_rate_destination(&bad_path), Err(ApiError::Invalid));
    }

    #[test]
    fn request_keeps_bearer_in_sensitive_header() {
        let transport = YoutubeHttpsTransport::new().unwrap();
        let url = Url::parse("https://www.googleapis.com/youtube/v3/search").unwrap();
        let request = transport.request(&url, "Bearer fake-test-token").unwrap();
        assert!(request.headers()[AUTHORIZATION].is_sensitive());
        assert_eq!(request.timeout(), Some(&REQUEST_TIMEOUT));
        assert!(request.url().query().is_none());
        assert!(!format!("{request:?}").contains("fake-test-token"));
    }

    #[test]
    fn rejects_destinations_outside_the_three_google_methods() {
        for raw in [
            "http://www.googleapis.com/youtube/v3/search",
            "https://www.googleapis.com.example.invalid/youtube/v3/search",
            "https://www.googleapis.com:444/youtube/v3/search",
            "https://user@www.googleapis.com/youtube/v3/search",
            "https://www.googleapis.com/youtube/v3/search#fragment",
            "https://www.googleapis.com/youtube/v3/videos/rate",
        ] {
            assert_eq!(
                validate_destination(&Url::parse(raw).unwrap()),
                Err(ApiError::Invalid)
            );
        }
    }

    #[test]
    fn refuses_redirect_without_contacting_target() {
        let source = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        source.set_nonblocking(true).unwrap();
        target.set_nonblocking(true).unwrap();
        let source_url = format!("http://{}/", source.local_addr().unwrap());
        let target_addr = target.local_addr().unwrap();
        let transport = YoutubeHttpsTransport {
            // Only the loopback witness relaxes HTTPS. The redirect policy is unchanged.
            client: client_builder().https_only(false).build().unwrap(),
        };
        let server = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut stream = loop {
                match source.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "source received no request");
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("loopback accept failed: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            loop {
                line.clear();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
            }
            write!(
                stream,
                "HTTP/1.1 302 Found\r\nLocation: http://{target_addr}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
        });
        let request = transport.client.get(source_url).build().unwrap();
        assert_eq!(transport.execute(request), Err(ApiError::Internal));
        server.join().unwrap();
        assert_eq!(
            target.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn response_body_is_bounded_and_requires_utf8() {
        assert_eq!(read_body(&b"{}"[..]), Ok("{}".to_owned()));
        assert_eq!(read_body(&[255][..]), Err(ApiError::Internal));
        let oversized = std::io::repeat(b'a').take(MAX_BODY_BYTES + 1);
        assert_eq!(read_body(oversized), Err(ApiError::Internal));
    }

    #[test]
    fn thumbnail_host_and_magic_bytes_are_strict() {
        assert!(is_allowed_thumbnail_url(
            &Url::parse("https://i.ytimg.com/vi/abc/mqdefault.jpg").unwrap()
        ));
        assert!(is_allowed_thumbnail_url(
            &Url::parse("https://yt3.ggpht.com/avatar=s88").unwrap()
        ));
        assert!(!is_allowed_thumbnail_url(
            &Url::parse("http://i.ytimg.com/vi/abc/mqdefault.jpg").unwrap()
        ));
        assert!(!is_allowed_thumbnail_url(
            &Url::parse("https://evil.example/vi/abc/mqdefault.jpg").unwrap()
        ));
        assert!(!is_allowed_thumbnail_url(
            &Url::parse("https://i.ytimg.com:444/vi/abc/mqdefault.jpg").unwrap()
        ));
        assert_eq!(
            sniff_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(
            sniff_image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            Some("image/png")
        );
        assert_eq!(
            sniff_image_mime(b"RIFF\x00\x00\x00\x00WEBP"),
            Some("image/webp")
        );
        assert_eq!(sniff_image_mime(b"<svg></svg>"), None);
    }
}
