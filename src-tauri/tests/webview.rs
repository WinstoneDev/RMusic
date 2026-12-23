#![cfg(target_os = "windows")]

use rmusic::navigation::{Policy, NEUTRAL_TITLE};
use std::{
    cell::Cell,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::WebviewWindow;
use url::Url;
use webview2_com::{
    take_pwstr, ContentLoadingEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, COREWEBVIEW2_WEB_ERROR_STATUS,
        COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    },
    NavigationCompletedEventHandler, NavigationStartingEventHandler, SourceChangedEventHandler,
};
use windows::{
    core::{BOOL, PWSTR},
    Win32::UI::WindowsAndMessaging::GetWindowTextW,
};

const CONFIRMED: &str = "RMusic — 127.0.0.1";
const LIMIT: Duration = Duration::from_secs(15);
const CANARY: &str =
    "<!doctype html><script>fetch('/executed', {cache:'no-store'})</script><p>Local test</p>";

#[derive(Default)]
struct Trap {
    connections: AtomicUsize,
    requests: AtomicUsize,
    executed: AtomicUsize,
    other: AtomicUsize,
}

fn serve_trap(mut stream: TcpStream, trap: &Trap) {
    trap.connections.fetch_add(1, Ordering::Relaxed);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut line = String::new();
    let mut reader = BufReader::new(&stream);
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let body = match line.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["GET", "/trap", _] => {
            trap.requests.fetch_add(1, Ordering::Relaxed);
            CANARY
        }
        ["GET", "/executed", _] => {
            trap.executed.fetch_add(1, Ordering::Relaxed);
            ""
        }
        _ => {
            trap.other.fetch_add(1, Ordering::Relaxed);
            ""
        }
    };
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
            break;
        }
    }
    drop(reader);
    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn source_is(view: Option<ICoreWebView2>, expected: &str) -> bool {
    let Some(view) = view else { return false };
    let mut uri = PWSTR::null();
    // SAFETY: called only from a WebView2 callback on its STA.
    unsafe { view.Source(&mut uri).is_ok() && take_pwstr(uri) == expected }
}

// All observers are installed after the application's native handlers.
// The view owns their lifetime, and this whole test uses a local fixture.
fn observe_refusal(
    window: &WebviewWindow,
    expected: String,
    other: u16,
) -> (Receiver<bool>, Arc<AtomicUsize>) {
    let (installed_tx, installed_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let violations = Arc::new(AtomicUsize::new(0));
    let errors = violations.clone();
    let owner = window.clone();
    window
        .with_webview(move |platform| {
            let result = (|| -> windows::core::Result<()> {
                let active = Rc::new(Cell::new(true));
                let start_active = active.clone();
                let redirected_id = Rc::new(Cell::new(None));
                let first_id = Rc::new(Cell::new(None));
                let hwnd = owner.hwnd().map_err(|_| windows::core::Error::empty())?;
                let start_id = redirected_id.clone();
                let start_errors = errors.clone();
                let mut token = 0;
                // SAFETY: with_webview and all callbacks run on the view's STA.
                unsafe {
                    let view = platform.controller().CoreWebView2()?;
                    view.add_NavigationStarting(
                        &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                            let args = args.ok_or_else(windows::core::Error::empty)?;
                            let mut uri = PWSTR::null();
                            args.Uri(&mut uri)?;
                            let url = Url::parse(&take_pwstr(uri)).ok();
                            if !start_active.get() {
                                return Ok(());
                            }
                            let mut title = [0u16; 128];
                            let length = GetWindowTextW(hwnd, &mut title) as usize;
                            if String::from_utf16_lossy(&title[..length]) != NEUTRAL_TITLE {
                                start_errors.fetch_add(1, Ordering::Relaxed);
                            }
                            if url.as_ref().is_some_and(|url| url.path() == "/forbidden") {
                                let mut id = 0;
                                args.NavigationId(&mut id)?;
                                first_id.set(Some(id));
                            }
                            if url.is_some_and(|url| url.port() == Some(other)) {
                                let mut id = 0;
                                let mut redirected = BOOL(0);
                                let mut cancelled = BOOL(0);
                                args.NavigationId(&mut id)?;
                                args.IsRedirected(&mut redirected)?;
                                args.Cancel(&mut cancelled)?;
                                if first_id.get() != Some(id)
                                    || !redirected.as_bool()
                                    || !cancelled.as_bool()
                                {
                                    start_errors.fetch_add(1, Ordering::Relaxed);
                                }
                                start_id.set(Some(id));
                            }
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    let source_active = active.clone();
                    let source_expected = expected.clone();
                    let source_errors = errors.clone();
                    view.add_SourceChanged(
                        &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                            if source_active.get() && !source_is(sender, &source_expected) {
                                source_errors.fetch_add(1, Ordering::Relaxed);
                            }
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    let content_active = active.clone();
                    let content_expected = expected.clone();
                    let content_errors = errors.clone();
                    view.add_ContentLoading(
                        &ContentLoadingEventHandler::create(Box::new(move |sender, _| {
                            if content_active.get() && !source_is(sender, &content_expected) {
                                content_errors.fetch_add(1, Ordering::Relaxed);
                            }
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    view.add_NavigationCompleted(
                        &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                            let args = args.ok_or_else(windows::core::Error::empty)?;
                            let mut id = 0;
                            args.NavigationId(&mut id)?;
                            if redirected_id.get() == Some(id) && active.get() {
                                let mut success = BOOL(0);
                                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                                args.IsSuccess(&mut success)?;
                                args.WebErrorStatus(&mut status)?;
                                let verified = !success.as_bool()
                                    && status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
                                    && source_is(sender, &expected);
                                active.set(false);
                                let _ = finish_tx.send(verified);
                            }
                            Ok(())
                        })),
                        &mut token,
                    )?;
                }
                Ok(())
            })();
            let _ = installed_tx.send(result.is_ok());
        })
        .unwrap();
    assert!(
        installed_rx.recv_timeout(LIMIT).unwrap(),
        "observers failed to install"
    );
    (finish_rx, violations)
}

fn serve(mut stream: TcpStream, events: Sender<String>, port: u16, other: u16) {
    let _ = stream.set_read_timeout(Some(LIMIT));
    let mut line = String::new();
    let mut reader = BufReader::new(&stream);
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let Some(path) = line.split_whitespace().nth(1) else {
        return;
    };
    let path = path.to_owned();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
            break;
        }
    }
    drop(reader);
    let _ = events.send(path.clone());
    match path.as_str() {
        "/redirect" | "/forbidden" => {
            let (target_port, target_path) = if path == "/redirect" {
                (port, "/slow")
            } else {
                (other, "/trap")
            };
            let _ = write!(stream, "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{target_port}{target_path}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        "/failure" => {}
        "/attachment" => {
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=rmusic-fixture.txt\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest");
        }
        _ => {
            if path == "/slow" {
                thread::sleep(Duration::from_secs(3));
            } else if path == "/second" {
                thread::sleep(Duration::from_secs(6));
            }
            let body = if path == "/trap" {
                CANARY
            } else if path == "/popup" {
                "<!doctype html><script>window.open('/popup-target')</script><p>Local test</p>"
            } else {
                "<!doctype html><title>untrusted page title</title><p>Local test</p>"
            };
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    }
}

fn wait_title(window: &WebviewWindow, expected: &str) {
    let deadline = Instant::now() + LIMIT;
    loop {
        if window.title().expect("native title") == expected {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "native title did not reach expected state: {expected}"
        );
        thread::sleep(Duration::from_millis(30));
    }
}

fn wait_request(events: &Receiver<String>, expected: &str) {
    let deadline = Instant::now() + LIMIT;
    loop {
        let path = events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("fixture request");
        if path == expected {
            return;
        }
    }
}
fn wait_counter(counter: &AtomicUsize) {
    let deadline = Instant::now() + LIMIT;
    while counter.load(Ordering::Relaxed) == 0 {
        assert!(
            Instant::now() < deadline,
            "fixture callback was not observed"
        );
        thread::sleep(Duration::from_millis(30));
    }
}

#[test]
#[ignore = "requires a Windows graphical session"]
fn native_navigation() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let trap_server = TcpListener::bind("127.0.0.1:0").unwrap();
    trap_server.set_nonblocking(true).unwrap();
    let port = server.local_addr().unwrap().port();
    let other = trap_server.local_addr().unwrap().port();
    let trap = Arc::new(Trap::default());
    let trap_listener = trap.clone();
    let shutdown = Arc::new(AtomicBool::new(false));
    let stop = shutdown.clone();
    let trap_worker = thread::spawn(move || {
        let mut workers = Vec::new();
        loop {
            match trap_server.accept() {
                Ok((stream, _)) => {
                    let trap = trap_listener.clone();
                    workers.push(thread::spawn(move || serve_trap(stream, &trap)));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("fixture accept error: {error}"),
            }
        }
        for worker in workers {
            worker.join().unwrap();
        }
    });
    let (events_tx, events_rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in server.incoming().flatten() {
            let events = events_tx.clone();
            thread::spawn(move || serve(stream, events, port, other));
        }
    });
    let profile = tempfile::tempdir().unwrap();
    let profile_path = profile.path().to_path_buf();
    let home = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
    let (result_tx, result_rx) = mpsc::channel();
    let app = tauri::Builder::default()
        .any_thread()
        .setup(move |app| {
            let policy = Policy::loopback_test(home.origin());
            let requests = Arc::new(rmusic::window::TestRequests {
                popups: AtomicUsize::new(0),
                downloads: AtomicUsize::new(0),
                download_path: profile_path.join("downloaded-fixture.txt"),
            });
            let window = rmusic::window::open(
                app.handle(),
                Some((policy, home.clone(), requests.clone())),
                Some(profile_path),
            )?;
            let handle = app.handle().clone();
            thread::spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let navigate = |path: &str| window.navigate(home.join(path).unwrap()).unwrap();
                    wait_title(&window, CONFIRMED);
                    navigate("redirect");
                    wait_request(&events_rx, "/slow");
                    wait_title(&window, NEUTRAL_TITLE);
                    wait_title(&window, CONFIRMED);
                    assert_eq!(window.url().unwrap().path(), "/slow");
                    navigate("redirect");
                    wait_request(&events_rx, "/slow");
                    wait_title(&window, NEUTRAL_TITLE);
                    navigate("second");
                    wait_request(&events_rx, "/second");
                    wait_title(&window, NEUTRAL_TITLE);
                    thread::sleep(Duration::from_secs(4));
                    assert_eq!(window.title().unwrap(), NEUTRAL_TITLE);
                    wait_title(&window, CONFIRMED);
                    navigate("trap");
                    wait_request(&events_rx, "/executed");
                    wait_title(&window, CONFIRMED);
                    let expected = home.join("trap").unwrap();
                    assert_eq!(window.url().unwrap(), expected);
                    let (finished, violations) =
                        observe_refusal(&window, expected.to_string(), other);
                    navigate("forbidden");
                    wait_request(&events_rx, "/forbidden");
                    wait_title(&window, NEUTRAL_TITLE);
                    assert!(
                        finished
                            .recv_timeout(LIMIT)
                            .expect("matching cancelled navigation"),
                        "refusal did not preserve the previous document"
                    );
                    assert_eq!(violations.load(Ordering::Relaxed), 0);
                    assert_eq!(window.url().unwrap(), expected);
                    assert_eq!(window.title().unwrap(), NEUTRAL_TITLE);
                    navigate("failure");
                    wait_request(&events_rx, "/failure");
                    thread::sleep(Duration::from_secs(3));
                    assert_eq!(window.title().unwrap(), NEUTRAL_TITLE);
                    navigate("success");
                    wait_title(&window, CONFIRMED);
                    navigate("popup");
                    wait_counter(&requests.popups);
                    wait_title(&window, CONFIRMED);
                    assert_eq!(window.url().unwrap().path(), "/popup");
                    thread::sleep(Duration::from_millis(500));
                    assert!(!events_rx.try_iter().any(|path| path == "/popup-target"));
                    navigate("attachment");
                    wait_counter(&requests.downloads);
                    thread::sleep(Duration::from_millis(500));
                    assert!(!requests.download_path.exists());
                    navigate("success");
                    wait_title(&window, CONFIRMED);
                    window.navigate(Url::parse("about:blank").unwrap()).unwrap();
                    wait_title(&window, NEUTRAL_TITLE);
                    assert_ne!(window.url().unwrap().as_str(), "about:blank");
                }));
                let _ = result_tx.send(result.is_ok());
                handle.exit(if result.is_ok() { 0 } else { 1 });
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .unwrap();
    let exit = app.run_return(|_, _| {});
    shutdown.store(true, Ordering::Release);
    trap_worker.join().unwrap();
    assert_eq!(exit, 0);
    assert!(result_rx.recv_timeout(LIMIT).unwrap(), "worker failed");
    println!(
        "D10 witness: TCP={}, GET /trap={}, other={}, executed={}",
        trap.connections.load(Ordering::Relaxed),
        trap.requests.load(Ordering::Relaxed),
        trap.other.load(Ordering::Relaxed),
        trap.executed.load(Ordering::Relaxed)
    );
    assert_eq!(trap.executed.load(Ordering::Relaxed), 0);
    drop(profile);
}
