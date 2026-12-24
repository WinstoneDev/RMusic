use base64::Engine as _;
use reqwest::{
    blocking::{Client, ClientBuilder},
    redirect::Policy,
};
use std::{
    io::Read,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
use url::Url;

const MAX_THUMBNAIL_BYTES: u64 = 160 * 1024;
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const THUMBNAIL_TIMEOUT: Duration = Duration::from_secs(5);
const THUMBNAIL_WORKERS: usize = 6;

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

pub(crate) fn is_allowed_thumbnail_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && matches!(
            url.host_str(),
            Some(
                "i.ytimg.com"
                    | "i9.ytimg.com"
                    | "yt3.ggpht.com"
                    | "yt3.googleusercontent.com"
                    | "lh3.googleusercontent.com"
            )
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
    fn refuses_redirect_without_contacting_target() {
        let source = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        source.set_nonblocking(true).unwrap();
        target.set_nonblocking(true).unwrap();
        let source_url = format!("http://{}/", source.local_addr().unwrap());
        let target_addr = target.local_addr().unwrap();
        // Only the loopback witness relaxes HTTPS. The redirect policy is unchanged.
        let client = client_builder().https_only(false).build().unwrap();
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
        let response = client.get(source_url).send().unwrap();
        assert_eq!(response.status().as_u16(), 302);
        server.join().unwrap();
        assert_eq!(
            target.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn thumbnail_host_and_magic_bytes_are_strict() {
        assert!(is_allowed_thumbnail_url(
            &Url::parse("https://i.ytimg.com/vi/abc/mqdefault.jpg").unwrap()
        ));
        assert!(is_allowed_thumbnail_url(
            &Url::parse("https://yt3.ggpht.com/avatar=s88").unwrap()
        ));
        assert!(is_allowed_thumbnail_url(
            &Url::parse("https://yt3.googleusercontent.com/cover=w120").unwrap()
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
