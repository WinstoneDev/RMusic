#![cfg(feature = "player-bench")]

use rmusic::player::{official_link, player_url};
use url::Url;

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
