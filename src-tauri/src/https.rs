use crate::api::{ApiError, HttpResponse, HttpTransport};
use reqwest::{
    blocking::{Client, ClientBuilder, Request},
    header::{HeaderValue, AUTHORIZATION},
    redirect::Policy,
};
use std::{io::Read, time::Duration};
use url::Url;

const MAX_BODY_BYTES: u64 = 2 * 1024 * 1024;
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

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

fn validate_destination(url: &Url) -> Result<(), ApiError> {
    if url.scheme() != "https"
        || url.host_str() != Some("www.googleapis.com")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || !matches!(
            url.path(),
            "/youtube/v3/search" | "/youtube/v3/playlists" | "/youtube/v3/playlistItems"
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
            "https://www.googleapis.com/youtube/v3/videos",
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
}
