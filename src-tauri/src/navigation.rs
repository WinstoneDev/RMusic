use url::{Origin, Url};

pub const HOME: &str = "https://music.youtube.com/";
pub const NEUTRAL_TITLE: &str = "RMusic — Navigation en cours";

#[derive(Clone)]
pub struct Policy {
    account: bool,
    test_origin: Option<Origin>,
}

impl Policy {
    pub fn production(account: bool) -> Self {
        Self {
            account,
            test_origin: None,
        }
    }

    // Supplied only by the separately compiled test executable.
    pub fn loopback_test(origin: Origin) -> Self {
        Self {
            account: false,
            test_origin: Some(origin),
        }
    }

    pub fn allows(&self, url: &Url) -> bool {
        if !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        if let Some(origin) = &self.test_origin {
            return url.origin() == *origin;
        }
        if url.scheme() != "https" || url.port_or_known_default() != Some(443) {
            return false;
        }
        match url.host_str() {
            Some("music.youtube.com" | "consent.youtube.com" | "consent.google.com") => true,
            Some("accounts.google.com" | "accounts.youtube.com") => self.account,
            Some("www.youtube.com" | "youtube.com") => {
                self.account && matches!(url.path(), "/signin" | "/signin_prompt")
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct Navigation {
    pending: Option<(u64, Origin)>,
}

impl Navigation {
    pub fn start(&mut self, id: u64, origin: Option<Origin>) {
        self.pending = origin.map(|origin| (id, origin));
    }

    pub fn invalidate(&mut self) {
        self.pending = None;
    }

    pub fn finish(
        &mut self,
        id: u64,
        success: bool,
        source: Option<&Url>,
        policy: &Policy,
    ) -> Option<String> {
        if self.pending.as_ref()?.0 != id {
            return None;
        }
        let (_, expected) = self.pending.take()?;
        let source = source?;
        if success && policy.allows(source) && source.origin() == expected {
            source.host_str().map(str::to_owned)
        } else {
            None
        }
    }
}
