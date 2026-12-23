use url::Url;

const YOUTUBE: &str = "https://www.youtube.com";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PlayerBounds {
    pub fn validated(x: f64, y: f64, width: f64, height: f64) -> Option<Self> {
        let valid = x.is_finite()
            && y.is_finite()
            && width.is_finite()
            && height.is_finite()
            && (0.0..=8192.0).contains(&x)
            && (0.0..=8192.0).contains(&y)
            && (200.0..=8192.0).contains(&width)
            && (150.0..=8192.0).contains(&height);
        valid.then_some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn player_url(id: &str) -> Option<Url> {
    valid_id(id).then(|| Url::parse(&format!("{YOUTUBE}/embed/{id}")).expect("validated video ID"))
}

pub fn official_link(url: &Url) -> Option<Url> {
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let segments = url.path_segments()?.collect::<Vec<_>>();
    let approved = match (url.host_str()?, segments.as_slice()) {
        ("www.youtube.com", [""]) => true,
        ("www.youtube.com", ["watch"]) => url
            .query_pairs()
            .any(|(name, value)| name == "v" && valid_id(&value)),
        ("www.youtube.com", ["channel" | "c" | "user", name]) => !name.is_empty(),
        ("www.youtube.com", [handle]) => handle.starts_with('@') && handle.len() > 1,
        ("support.google.com", ["youtube", "answer", article]) => {
            !article.is_empty() && article.bytes().all(|byte| byte.is_ascii_digit())
        }
        ("youtu.be", [id]) => valid_id(id),
        _ => false,
    };
    approved.then(|| url.clone())
}

#[cfg(windows)]
pub(crate) fn defer(app: &tauri::AppHandle, task: impl FnOnce() + Send + 'static) {
    let app = app.clone();
    // On the UI thread, run_on_main_thread runs inline. Use the event queue so
    // the native WebView2 callback can return before creating/destroying a view.
    std::thread::spawn(move || {
        let _ = app.run_on_main_thread(task);
    });
}

#[cfg(all(windows, feature = "player-bench"))]
fn selection(url: &Url) -> Option<Url> {
    if url.origin().ascii_serialization() != "http://tauri.localhost" || url.path() != "/selection"
    {
        return None;
    }
    let mut query = url.query_pairs();
    let (key, id) = query.next()?;
    (key == "video" && query.next().is_none()).then_some(())?;
    player_url(&id)
}

pub const STUDIO_PLAYER_LABEL: &str = "player";

#[cfg(all(windows, feature = "player-bench"))]
const PLAYER: &str = "reading-bench-player";
#[cfg(all(windows, feature = "player-bench"))]
const FORM: &str = "reading-bench-form";
#[cfg(all(windows, feature = "player-bench"))]
const READY: &str = "RMusic T04 — Identité conforme";

#[cfg(windows)]
pub fn close_studio_player(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(player) = app.get_webview_window(STUDIO_PLAYER_LABEL) {
        let _ = player.destroy();
    }
}

#[cfg(not(windows))]
pub fn close_studio_player(_app: &tauri::AppHandle) {}

#[cfg(windows)]
pub fn open_studio_player(
    app: &tauri::AppHandle,
    owner: &tauri::WebviewWindow,
    destination: Url,
    bounds: Option<PlayerBounds>,
) -> tauri::Result<()> {
    use tauri::webview::{PermissionKind, PermissionResponse};
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

    let package_name = crate::platform::current_package_name()
        .ok_or_else(|| tauri::Error::Io(std::io::Error::other("missing package identity")))?;
    // Destroy any existing player before creating a new one (no double sound).
    close_studio_player(app);
    let profile = app
        .path()
        .app_local_data_dir()?
        .join("studio-player-webview");
    let initial_w = bounds.map_or(426.0, |b| b.width);
    let initial_h = bounds.map_or(240.0, |b| b.height);
    let player = WebviewWindowBuilder::new(
        app,
        STUDIO_PLAYER_LABEL,
        WebviewUrl::External("about:blank".parse().expect("fixed URL")),
    )
    .title("RMusic — Lecteur officiel")
    .decorations(bounds.is_none())
    .skip_taskbar(bounds.is_some())
    .shadow(bounds.is_none())
    .inner_size(initial_w, initial_h)
    .min_inner_size(200.0, 150.0)
    .visible(false)
    .data_directory(profile)
    .incognito(true)
    .disable_drag_drop_handler()
    .devtools(false)
    .zoom_hotkeys_enabled(false)
    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
    .on_download(|_, _| false)
    .on_permission_request(|_, kind| match kind {
        PermissionKind::MediaKeySystemAccess => PermissionResponse::Default,
        _ => PermissionResponse::Deny,
    })
    .build()?;
    if let Some(dock_bounds) = bounds {
        crate::platform::dock_player_window(&player, owner, dock_bounds);
    }
    crate::platform::install_player_for_host(&player, owner, destination, &package_name)
}

#[cfg(windows)]
pub fn reposition_studio_player(
    app: &tauri::AppHandle,
    owner: &tauri::WebviewWindow,
    bounds: PlayerBounds,
) -> bool {
    use tauri::Manager;
    let Some(player) = app.get_webview_window(STUDIO_PLAYER_LABEL) else {
        return false;
    };
    crate::platform::reposition_player_window(&player, owner, bounds)
}

#[cfg(not(windows))]
pub fn open_studio_player(
    _app: &tauri::AppHandle,
    _owner: &tauri::WebviewWindow,
    _destination: Url,
    _bounds: Option<PlayerBounds>,
) -> tauri::Result<()> {
    Err(tauri::Error::Io(std::io::Error::other(
        "player identity not yet qualified on this OS",
    )))
}

#[cfg(not(windows))]
pub fn reposition_studio_player(
    _app: &tauri::AppHandle,
    _owner: &tauri::WebviewWindow,
    _bounds: PlayerBounds,
) -> bool {
    false
}

#[cfg(all(windows, feature = "player-bench"))]
pub fn open_bench(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::webview::NewWindowResponse;
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

    let profile = app
        .path()
        .app_local_data_dir()?
        .join("reading-bench-webview");
    let installed = crate::has_identity_bench_package();
    let handle = app.clone();
    let form = WebviewWindowBuilder::new(
        app,
        FORM,
        if installed {
            WebviewUrl::App("index.html".into())
        } else {
            WebviewUrl::External("about:blank".parse().expect("fixed URL"))
        },
    )
    .title(if installed {
        READY
    } else {
        "RMusic T04 — Identité refusée"
    })
    .inner_size(640.0, 360.0)
    .data_directory(profile)
    .incognito(true)
    .disable_javascript()
    .devtools(false)
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .on_download(|_, _| false)
    .on_navigation(move |url| {
        if !installed {
            return url.as_str() == "about:blank";
        }
        if matches!(
            url.as_str(),
            "http://tauri.localhost/" | "http://tauri.localhost/index.html"
        ) {
            return true;
        }
        if let Some(destination) = selection(url) {
            let queued = handle.clone();
            defer(&handle, move || {
                if let Some(form) = queued.get_webview_window(FORM) {
                    if queued.get_webview_window(PLAYER).is_some() {
                        let _ = form.set_title(
                            "RMusic T04 — Fermez le lecteur avant de choisir un autre titre",
                        );
                        return;
                    }
                    let _ = form.set_title(READY);
                    if open_player(&form, destination).is_err() {
                        let _ = form.set_title("RMusic T04 — Ouverture du lecteur impossible");
                    }
                }
            });
        }
        false
    })
    .build()?;
    let handle = app.clone();
    form.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed
        ) {
            if let Some(player) = handle.get_webview_window(PLAYER) {
                let _ = player.destroy();
            }
        }
    });
    Ok(())
}

#[cfg(all(windows, feature = "player-bench"))]
fn open_player(form: &tauri::WebviewWindow, destination: Url) -> tauri::Result<()> {
    use tauri::webview::{PermissionKind, PermissionResponse};
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

    let profile = form
        .path()
        .app_local_data_dir()?
        .join("reading-bench-player-webview");
    let player = WebviewWindowBuilder::new(
        form,
        PLAYER,
        WebviewUrl::External("about:blank".parse().expect("fixed URL")),
    )
    .title("RMusic T04 — Vérification du Referer")
    .inner_size(640.0, 360.0)
    .min_inner_size(480.0, 270.0)
    .visible(false)
    .data_directory(profile)
    .incognito(true)
    .disable_drag_drop_handler()
    .devtools(false)
    .zoom_hotkeys_enabled(false)
    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
    .on_download(|_, _| false)
    .on_permission_request(|_, kind| match kind {
        PermissionKind::MediaKeySystemAccess => PermissionResponse::Default,
        _ => PermissionResponse::Deny,
    })
    .build()?;
    crate::platform::install_player(&player, form, destination)
}
