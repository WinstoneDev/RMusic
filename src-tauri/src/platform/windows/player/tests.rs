use super::{install_player, register, start_fetch, Pending, REFUSED, VERIFIED};
use std::{
    cell::Cell,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use url::Url;
use webview2_com::{
    take_pwstr, ContentLoadingEventHandler, LaunchingExternalUriSchemeEventHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2_18},
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, SourceChangedEventHandler,
};
use windows::core::{Error, Interface, BOOL, PWSTR};

const LIMIT: Duration = Duration::from_secs(12);

#[test]
fn needs_both_proofs_in_either_order() {
    let response_first = Pending::default();
    response_first.observed.set(Some(true));
    assert_eq!(response_first.verdict(), None);
    response_first.completed.set(Some(true));
    assert_eq!(response_first.verdict(), Some(true));

    let navigation_first = Pending::default();
    navigation_first.completed.set(Some(true));
    assert_eq!(navigation_first.verdict(), None);
    navigation_first.observed.set(Some(true));
    assert_eq!(navigation_first.verdict(), Some(true));

    response_first.redirected.set(true);
    assert_eq!(response_first.verdict(), Some(false));
    navigation_first.observed.set(Some(false));
    assert_eq!(navigation_first.verdict(), Some(false));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Control,
    Frame,
    Image,
    ControlMarker,
    SameSeed,
    OtherSeed,
    SameTarget,
    OtherTarget,
    TrapMarker,
    Ancillary,
}

#[derive(Debug)]
enum Traffic {
    ConnectionOnly,
    Request(Route, bool, bool),
    Ambiguous,
}

fn serve(mut stream: TcpStream, other: &str) -> std::io::Result<Traffic> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut request = BufReader::new(&stream);
    match request.fill_buf() {
        Ok([]) => return Ok(Traffic::ConnectionOnly),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            return Ok(Traffic::ConnectionOnly);
        }
        Err(error) => return Err(error),
        Ok(_) => {}
    }
    let mut line = String::new();
    request.read_line(&mut line)?;
    let fields = line.split_whitespace().collect::<Vec<_>>();
    let ["GET", path, "HTTP/1.1"] = fields.as_slice() else {
        return Ok(Traffic::Ambiguous);
    };
    let route = match *path {
        "/embed/control" => Route::Control,
        "/frame" => Route::Frame,
        "/image" => Route::Image,
        "/control-marker" => Route::ControlMarker,
        "/embed/same" => Route::SameSeed,
        "/embed/other" => Route::OtherSeed,
        "/same-target" => Route::SameTarget,
        "/other-target" => Route::OtherTarget,
        "/trap-marker" => Route::TrapMarker,
        _ => Route::Ancillary,
    };
    let mut has_identity = false;
    let mut exact = false;
    loop {
        line.clear();
        if request.read_line(&mut line)? == 0 {
            return Ok(Traffic::Ambiguous);
        }
        if line == "\r\n" {
            break;
        }
        if let Some((header, value)) = line.split_once(':') {
            if header.eq_ignore_ascii_case("referer") {
                let value = value.trim();
                has_identity |= value
                    .to_ascii_lowercase()
                    .contains(crate::IDENTITY_BENCH_NAME);
                exact |= value == format!("https://{}/", crate::IDENTITY_BENCH_NAME);
            }
        }
    }

    let (status, body) = match route {
        Route::Control => (
            "200 OK".to_owned(),
            "<iframe src='/frame'></iframe><img src='/image'><script>fetch('/control-marker')</script>",
        ),
        Route::SameSeed => ("302 Found\r\nLocation: /same-target".to_owned(), ""),
        Route::OtherSeed => (format!("302 Found\r\nLocation: {other}/other-target"), ""),
        Route::SameTarget | Route::OtherTarget => {
            ("200 OK".to_owned(), "<script>fetch('/trap-marker')</script>")
        }
        _ => ("200 OK".to_owned(), ""),
    };
    // A canceled navigation may close its connection after the complete request.
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    Ok(Traffic::Request(route, has_identity, exact))
}

fn start_server(
    listener: TcpListener,
    other: String,
    stop: Arc<AtomicBool>,
    seen: mpsc::Sender<Traffic>,
) -> thread::JoinHandle<()> {
    listener.set_nonblocking(true).unwrap();
    thread::spawn(move || {
        let mut requests = Vec::new();
        loop {
            match listener.accept() {
                Ok((socket, _)) => {
                    let seen = seen.clone();
                    let other = other.clone();
                    requests.push(thread::spawn(move || {
                        let outcome = serve(socket, &other).unwrap_or(Traffic::Ambiguous);
                        let _ = seen.send(outcome);
                    }));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => panic!("fixture listener failed"),
            }
        }
        for request in requests {
            request.join().unwrap();
        }
    })
}

fn wait_for(criterion: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + LIMIT;
    while Instant::now() < deadline {
        if check() {
            return;
        }
        thread::sleep(Duration::from_millis(25));
    }
    panic!("{criterion}");
}

#[derive(Debug)]
enum NavigationProof {
    Started(bool),
    Canceled {
        success: bool,
        fetch_refused: bool,
        blank: bool,
        hidden: bool,
    },
    Violation,
}

fn source_is_blank(view: Option<ICoreWebView2>) -> bool {
    view.is_some_and(|view| {
        let mut source = PWSTR::null();
        // SAFETY: this reads the current source on the callback's STA.
        unsafe { view.Source(&mut source).is_ok() && take_pwstr(source) == "about:blank" }
    })
}

// Installed after the actual policy to observe the final Cancel value.
unsafe fn observe_redirect(
    view: &ICoreWebView2,
    seed: String,
    player: WebviewWindow,
    proof: mpsc::Sender<NavigationProof>,
    pending: Rc<Pending>,
) -> windows::core::Result<()> {
    let id = Rc::new(Cell::new(None));
    let started = id.clone();
    let starting = proof.clone();
    let mut token = 0;
    view.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let args = args.ok_or_else(Error::empty)?;
            let mut uri = PWSTR::null();
            let mut nav = 0;
            let mut redirect = BOOL(0);
            let mut cancel = BOOL(0);
            args.Uri(&mut uri)?;
            args.NavigationId(&mut nav)?;
            args.IsRedirected(&mut redirect)?;
            args.Cancel(&mut cancel)?;
            let uri = take_pwstr(uri);
            let observation = if uri == seed && !redirect.as_bool() {
                NavigationProof::Started(started.replace(Some(nav)).is_none() && !cancel.as_bool())
            } else {
                NavigationProof::Violation
            };
            let _ = starting.send(observation);
            Ok(())
        })),
        &mut token,
    )?;
    let source = proof.clone();
    view.add_SourceChanged(
        &SourceChangedEventHandler::create(Box::new(move |sender, _| {
            if !source_is_blank(sender) {
                let _ = source.send(NavigationProof::Violation);
            }
            Ok(())
        })),
        &mut token,
    )?;
    let content = proof.clone();
    let content_id = id.clone();
    view.add_ContentLoading(
        &ContentLoadingEventHandler::create(Box::new(move |sender, args| {
            let mut nav = 0;
            args.ok_or_else(Error::empty)?.NavigationId(&mut nav)?;
            if content_id.get() == Some(nav) || !source_is_blank(sender) {
                let _ = content.send(NavigationProof::Violation);
            }
            Ok(())
        })),
        &mut token,
    )?;
    let completion = proof.clone();
    view.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
            let args = args.ok_or_else(Error::empty)?;
            let mut nav = 0;
            args.NavigationId(&mut nav)?;
            if id.get() == Some(nav) {
                let mut success = BOOL(0);
                args.IsSuccess(&mut success)?;
                let _ = completion.send(NavigationProof::Canceled {
                    success: success.as_bool(),
                    fetch_refused: pending.fetch_refused.get(),
                    blank: source_is_blank(sender),
                    hidden: player.title().is_ok_and(|title| title != VERIFIED)
                        && player.is_visible().is_ok_and(|visible| !visible),
                });
            }
            Ok(())
        })),
        &mut token,
    )?;
    let popup = proof.clone();
    view.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |_, _| {
            let _ = popup.send(NavigationProof::Violation);
            Ok(())
        })),
        &mut token,
    )?;
    view.cast::<ICoreWebView2_18>()?
        .add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, _| {
                let _ = proof.send(NavigationProof::Violation);
                Ok(())
            })),
            &mut token,
        )
}

fn start_redirect(
    player: &WebviewWindow,
    form: &WebviewWindow,
    seed: String,
) -> mpsc::Receiver<NavigationProof> {
    let window = player.clone();
    let form = form.clone();
    let (proof, observed) = mpsc::channel();
    player
        .with_webview(move |platform| {
            // SAFETY: all native interfaces are used on the WebView2 STA.
            let result = unsafe {
                (|| {
                    let controller = platform.controller();
                    let hwnd = window.hwnd().map_err(|_| Error::empty())?;
                    let (pending, finish) = register(
                        &controller,
                        hwnd,
                        (&window, &form),
                        &seed,
                        &format!("https://{}/", crate::IDENTITY_BENCH_NAME),
                        Arc::new(AtomicBool::new(true)),
                        true,
                    )?;
                    let view = controller.CoreWebView2()?;
                    observe_redirect(&view, seed.clone(), window, proof.clone(), pending.clone())?;
                    start_fetch(
                        &view,
                        &seed,
                        &format!("https://{}/", crate::IDENTITY_BENCH_NAME),
                        pending,
                        finish,
                    )
                })()
            };
            if result.is_err() {
                let _ = proof.send(NavigationProof::Violation);
            }
        })
        .unwrap();
    observed
}

fn verify_traffic(traffic: impl Iterator<Item = Traffic>) {
    let mut seen = Vec::new();
    let mut connections = 0;
    let mut failures = Vec::new();
    for event in traffic {
        match event {
            Traffic::ConnectionOnly => connections += 1,
            Traffic::Ambiguous => failures.push("incomplete fixture request".to_owned()),
            Traffic::Request(route, identity, exact) => {
                let initial = matches!(route, Route::Control | Route::SameSeed | Route::OtherSeed);
                if matches!(route, Route::SameTarget | Route::OtherTarget) {
                    println!("{route:?} GET: package identity {identity}, exact value {exact}");
                }
                if (identity, exact) != (initial, initial)
                    || matches!(
                        route,
                        Route::SameTarget | Route::OtherTarget | Route::TrapMarker
                    )
                {
                    failures.push(format!(
                        "unexpected traffic: {route:?}, identity {identity}, exact {exact}"
                    ));
                }
                seen.push(route);
            }
        }
    }
    for required in [
        Route::Control,
        Route::Frame,
        Route::Image,
        Route::ControlMarker,
        Route::SameSeed,
        Route::OtherSeed,
    ] {
        if !seen.contains(&required) {
            failures.push(format!("missing {required:?}"));
        }
    }
    println!(
        "T04 fixture: same target GET {}, other target GET {}, ancillary {}, TCP only {connections}",
        seen.iter().filter(|&&route| route == Route::SameTarget).count(),
        seen.iter().filter(|&&route| route == Route::OtherTarget).count(),
        seen.iter().filter(|&&route| route == Route::Ancillary).count(),
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn scenario(name: &str, check: impl FnOnce()) -> bool {
    let passed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)).is_ok();
    println!("{name}: {}", if passed { "passed" } else { "failed" });
    passed
}

#[test]
#[ignore = "requires a Windows graphical session"]
fn player_network_and_minimize() {
    let main = TcpListener::bind("127.0.0.1:0").unwrap();
    let trap = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", main.local_addr().unwrap());
    let other = format!("http://{}", trap.local_addr().unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let (seen_tx, seen_rx) = mpsc::channel();
    let servers = [
        start_server(main, other.clone(), stop.clone(), seen_tx.clone()),
        start_server(trap, other.clone(), stop.clone(), seen_tx),
    ];
    let profile = tempfile::tempdir().unwrap();
    let path = profile.path().to_owned();
    let finished = stop.clone();
    let app = tauri::Builder::default()
        .any_thread()
        .setup(move |app| {
            let inert = WebviewUrl::External("about:blank".parse().unwrap());
            let form = WebviewWindowBuilder::new(app, "fixture-form", inert.clone()).build()?;
            let fixture = |name| {
                WebviewWindowBuilder::new(app, name, inert.clone())
                    .visible(false)
                    .data_directory(path.join(name))
                    .incognito(true)
                    .build()
            };
            let player = fixture("fixture-player")?;
            let same = fixture("fixture-same")?;
            let cross = fixture("fixture-other")?;
            install_player(
                &player,
                &form,
                Url::parse(&format!("{origin}/embed/control")).unwrap(),
            )?;
            let handle = app.handle().clone();
            thread::spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut passed = scenario("positive native navigation", || {
                        wait_for("positive navigation must be verified", || {
                            player.title().is_ok_and(|title| title == VERIFIED)
                        });
                    });
                    passed &= scenario("minimize", || {
                        assert!(player.title().is_ok_and(|title| title == VERIFIED));
                        player.minimize().unwrap();
                        wait_for("minimizing must destroy the player", || {
                            handle.get_webview_window("fixture-player").is_none()
                        });
                    });
                    for (window, seed) in [(&same, "/embed/same"), (&cross, "/embed/other")] {
                        let observed = start_redirect(window, &form, format!("{origin}{seed}"));
                        passed &= scenario(seed, || {
                            for (expected, check) in [
                                ("initial navigation", 0),
                                ("completion refused by Fetch", 1),
                            ] {
                                let next = observed.recv_timeout(LIMIT);
                                assert!(
                                    matches!(
                                        (check, &next),
                                        (0, Ok(NavigationProof::Started(true)))
                                            | (
                                                1,
                                                Ok(NavigationProof::Canceled {
                                                    success: false,
                                                    fetch_refused: true,
                                                    blank: true,
                                                    hidden: true
                                                })
                                            )
                                    ),
                                    "missing native proof: {expected} for {seed}: {next:?}"
                                );
                            }
                            wait_for("redirect must destroy the player", || {
                                handle.get_webview_window(window.label()).is_none()
                            });
                            assert!(form.title().is_ok_and(|title| title.starts_with(REFUSED)));
                            assert!(observed.try_recv().is_err());
                        });
                    }
                    thread::sleep(Duration::from_millis(500));
                    finished.store(true, Ordering::Release);
                    for server in servers {
                        server.join().unwrap();
                    }
                    passed &= scenario("server traffic", || verify_traffic(seen_rx.try_iter()));
                    assert!(passed, "T04 fixture failed");
                }));
                finished.store(true, Ordering::Release);
                handle.exit(if result.is_ok() { 0 } else { 1 });
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .unwrap();
    assert_eq!(app.run_return(|_, _| {}), 0);
}
