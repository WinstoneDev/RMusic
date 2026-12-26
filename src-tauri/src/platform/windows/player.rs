use crate::player::{defer, official_link};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{Manager, WebviewWindow};
use url::Url;
use webview2_com::{
    take_pwstr, CallDevToolsProtocolMethodCompletedHandler,
    DevToolsProtocolEventReceivedEventHandler, LaunchingExternalUriSchemeEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2Controller, ICoreWebView2HttpRequestHeaders,
        ICoreWebView2Settings3, ICoreWebView2_18, ICoreWebView2_2, ICoreWebView2_22,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
    },
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, WebResourceRequestedEventHandler,
    WebResourceResponseReceivedEventHandler,
};
use windows::{
    core::{Error, Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass, ShellExecuteW},
            WindowsAndMessaging::{
                GetClientRect, GetWindowLongPtrW, SetParent, SetWindowLongPtrW, SetWindowPos,
                ShowWindow, GWL_EXSTYLE, GWL_STYLE, SC_MINIMIZE, SIZE_MINIMIZED, SWP_FRAMECHANGED,
                SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWNA, SW_SHOWNORMAL, WM_CLOSE, WM_NCDESTROY,
                WM_SHOWWINDOW, WM_SIZE, WM_SYSCOMMAND, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
                WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
                WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
            },
        },
    },
};

/// Type des styles de fenêtre dans `GetWindowLongPtrW`, selon la taille des pointeurs.
#[cfg(target_pointer_width = "32")]
type WindowLong = i32;
#[cfg(not(target_pointer_width = "32"))]
type WindowLong = isize;

const HEADER: PCWSTR = windows::core::w!("Referer");
const VERIFIED: &str = "RMusic — Lecteur officiel vérifié";
const REFUSED: &str = "RMusic — Identification du lecteur non vérifiée";

#[cfg(test)]
mod tests;

#[cfg(any(test, feature = "player-bench"))]
pub(crate) fn install_player(
    player: &WebviewWindow,
    form: &WebviewWindow,
    destination: Url,
) -> tauri::Result<()> {
    install_player_for_host(player, form, destination, crate::IDENTITY_BENCH_NAME)
}

pub(crate) fn dock_player_window(
    player: &WebviewWindow,
    owner: &WebviewWindow,
    bounds: crate::player::PlayerBounds,
) -> bool {
    let (Ok(player_hwnd), Ok(owner_hwnd)) = (player.hwnd(), owner.hwnd()) else {
        return false;
    };
    let scale = owner.scale_factor().unwrap_or(1.0);
    // SAFETY: both HWNDs belong to live Tauri windows in this process.
    // Reparenting converts the isolated player window into a true WS_CHILD
    // docked inside the Studio window so it moves and minimizes with it.
    unsafe {
        let owner_style = GetWindowLongPtrW(owner_hwnd, GWL_STYLE);
        let _ = SetWindowLongPtrW(
            owner_hwnd,
            GWL_STYLE,
            owner_style | WS_CLIPCHILDREN.0 as WindowLong,
        );
        let style = GetWindowLongPtrW(player_hwnd, GWL_STYLE);
        let remove = WS_POPUP.0
            | WS_CAPTION.0
            | WS_THICKFRAME.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0;
        let new_style = (style & !(remove as WindowLong))
            | (WS_CHILD.0 | WS_CLIPSIBLINGS.0 | WS_CLIPCHILDREN.0) as WindowLong;
        let _ = SetWindowLongPtrW(player_hwnd, GWL_STYLE, new_style);
        let ex_style = GetWindowLongPtrW(player_hwnd, GWL_EXSTYLE);
        let new_ex_style = ex_style & !((WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0) as WindowLong);
        let _ = SetWindowLongPtrW(player_hwnd, GWL_EXSTYLE, new_ex_style);
        let _ = SetParent(player_hwnd, Some(owner_hwnd));
    }
    apply_clamped_bounds(player_hwnd, owner_hwnd, bounds, scale, SWP_FRAMECHANGED)
}

pub(crate) fn reposition_player_window(
    player: &WebviewWindow,
    owner: &WebviewWindow,
    bounds: crate::player::PlayerBounds,
) -> bool {
    let (Ok(player_hwnd), Ok(owner_hwnd)) = (player.hwnd(), owner.hwnd()) else {
        return false;
    };
    let scale = owner.scale_factor().unwrap_or(1.0);
    apply_clamped_bounds(
        player_hwnd,
        owner_hwnd,
        bounds,
        scale,
        SWP_NOZORDER | SWP_NOACTIVATE,
    )
}

fn apply_clamped_bounds(
    player_hwnd: HWND,
    owner_hwnd: HWND,
    bounds: crate::player::PlayerBounds,
    scale: f64,
    flags: windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS,
) -> bool {
    let mut client = RECT::default();
    // SAFETY: owner_hwnd is a live window owned by this process.
    let ok = unsafe { GetClientRect(owner_hwnd, &mut client) }.is_ok();
    if !ok {
        return false;
    }
    let client_w = (client.right - client.left).max(0);
    let client_h = (client.bottom - client.top).max(0);
    let x = (bounds.x * scale).round().clamp(0.0, client_w as f64) as i32;
    let y = (bounds.y * scale).round().clamp(0.0, client_h as f64) as i32;
    let max_w = (client_w - x).max(1);
    let max_h = (client_h - y).max(1);
    let w = (bounds.width * scale).round().clamp(1.0, max_w as f64) as i32;
    let h = (bounds.height * scale).round().clamp(1.0, max_h as f64) as i32;
    // SAFETY: player_hwnd is a live child window reparented to owner_hwnd.
    unsafe { SetWindowPos(player_hwnd, None, x, y, w, h, flags).is_ok() }
}

pub(crate) fn install_player_for_host(
    player: &WebviewWindow,
    form: &WebviewWindow,
    destination: Url,
    package_name: &str,
) -> tauri::Result<()> {
    let referrer = format!("https://{package_name}/");
    let active = Arc::new(AtomicBool::new(true));
    let timeout = active.clone();
    let player_window = player.clone();
    let form_window = form.clone();
    player.with_webview(move |platform| {
        // SAFETY: all WebView2 interfaces and the HWND belong to this UI thread.
        let result = unsafe {
            let controller = platform.controller();
            let hwnd = player_window.hwnd().map_err(|_| Error::empty());
            hwnd.and_then(|hwnd| {
                let (pending, finish) = register(
                    &controller,
                    hwnd,
                    (&player_window, &form_window),
                    destination.as_str(),
                    &referrer,
                    active.clone(),
                    #[cfg(test)]
                    false,
                )?;
                start_fetch(
                    &controller.CoreWebView2()?,
                    destination.as_str(),
                    &referrer,
                    pending,
                    finish,
                )
            })
        };
        if result.is_err() && active.swap(false, Ordering::AcqRel) {
            stop(&player_window, &form_window, Some("init"));
        }
    })?;
    let player = player.clone();
    let form = form.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        if timeout.load(Ordering::Acquire) {
            let handle = player.app_handle().clone();
            let _ = handle.run_on_main_thread(move || {
                if timeout.swap(false, Ordering::AcqRel) {
                    stop(&player, &form, Some("timeout"));
                }
            });
        }
    });
    Ok(())
}

fn stop(player: &WebviewWindow, form: &WebviewWindow, reason: Option<&'static str>) {
    let title = match reason {
        Some(reason) => format!("{REFUSED} ({reason})"),
        None => REFUSED.to_owned(),
    };
    let _ = form.set_title(&title);
    let _ = player.destroy();
}

#[derive(Default)]
struct Pending {
    navigation: Cell<Option<u64>>,
    redirected: Cell<bool>,
    fetch_refused: Cell<bool>,
    supplied: Cell<bool>,
    stripped_same: Cell<bool>,
    stripped_other: Cell<bool>,
    observed: Cell<Option<bool>>,
    completed: Cell<Option<bool>>,
    reason: Cell<Option<&'static str>>,
}

impl Pending {
    fn set_reason(&self, reason: &'static str) {
        if self.reason.get().is_none() {
            self.reason.set(Some(reason));
        }
    }

    fn verdict(&self) -> Option<bool> {
        if self.redirected.get() {
            return Some(false);
        }
        match (self.completed.get(), self.observed.get()) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        }
    }
}

// SAFETY: called and retained only on the controller's STA. Callback arguments
// are scoped to their events. Each returned PWSTR is consumed with take_pwstr.
type FinishNavigation = Rc<dyn Fn()>;

unsafe fn register(
    controller: &ICoreWebView2Controller,
    hwnd: HWND,
    (player, form): (&WebviewWindow, &WebviewWindow),
    destination: &str,
    referrer: &str,
    active: Arc<AtomicBool>,
    #[cfg(test)] await_canceled_completion: bool,
) -> windows::core::Result<(Rc<Pending>, FinishNavigation)> {
    let view = controller.CoreWebView2()?;
    let settings = view.Settings()?;
    settings.SetIsWebMessageEnabled(false)?;
    settings.SetAreHostObjectsAllowed(false)?;
    settings.SetAreDefaultContextMenusEnabled(false)?;
    settings.SetIsZoomControlEnabled(false)?;
    settings
        .cast::<ICoreWebView2Settings3>()?
        .SetAreBrowserAcceleratorKeysEnabled(false)?;
    install_lifetime_hook(hwnd, controller, player, active.clone())?;
    let pending = Rc::new(Pending::default());
    let player = player.clone();
    let form = form.clone();
    let state = pending.clone();
    let finish: Rc<dyn Fn()> = Rc::new(move || {
        #[cfg(test)]
        if await_canceled_completion && state.redirected.get() && state.completed.get().is_none() {
            return;
        }
        if let Some(verified) = state.verdict() {
            if !active.swap(false, Ordering::AcqRel) {
                return;
            }
            if verified {
                let _ = player.set_title(VERIFIED);
                if let Ok(hwnd) = player.hwnd() {
                    // SAFETY: hwnd is a live player window on this UI thread.
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOWNA);
                    }
                } else {
                    let _ = player.show();
                }
            } else {
                let app = player.app_handle().clone();
                let (player, form) = (player.clone(), form.clone());
                let reason = state.reason.get();
                defer(&app, move || stop(&player, &form, reason));
            }
        }
    });
    register_navigation(&view, destination, pending.clone(), finish.clone())?;
    register_request(&view, destination, referrer, pending.clone())?;
    register_verification(
        &view,
        destination,
        referrer,
        pending.clone(),
        finish.clone(),
    )?;
    let mut token = 0;
    let destination = destination.to_owned();
    let completed = pending.clone();
    let finish_completed = finish.clone();
    view.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else { return Ok(()) };
            let mut id = 0;
            args.NavigationId(&mut id)?;
            if completed.navigation.get() != Some(id) {
                return Ok(());
            }
            let mut success = BOOL(0);
            let is_ok = args.IsSuccess(&mut success).is_ok() && success.as_bool();
            let source_ok = sender.is_some_and(|view| {
                let mut source = PWSTR::null();
                view.Source(&mut source).is_ok() && take_pwstr(source) == destination
            });
            if !is_ok {
                completed.set_reason("nav-failed");
            } else if !source_ok {
                completed.set_reason("nav-source");
            }
            completed.completed.set(Some(is_ok && source_ok));
            finish_completed();
            Ok(())
        })),
        &mut token,
    )?;
    Ok((pending, finish))
}

unsafe fn start_fetch(
    view: &ICoreWebView2,
    destination: &str,
    referrer: &str,
    pending: Rc<Pending>,
    finish: FinishNavigation,
) -> windows::core::Result<()> {
    let receiver =
        view.GetDevToolsProtocolEventReceiver(windows::core::w!("Fetch.requestPaused"))?;
    let mut token = 0;
    let response_pending = pending.clone();
    let response_finish = finish.clone();
    let expected = destination.to_owned();
    let expected_referrer = referrer.to_owned();
    receiver.add_DevToolsProtocolEventReceived(
        &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |sender, args| {
            let result = (|| {
                let view = sender.ok_or_else(Error::empty)?;
                let mut payload = PWSTR::null();
                args.ok_or_else(Error::empty)?
                    .ParameterObjectAsJson(&mut payload)?;
                let payload: Value = serde_json::from_str(&take_pwstr(payload)).map_err(|_| {
                    response_pending.set_reason("fetch-payload");
                    Error::empty()
                })?;
                let id = payload["requestId"].as_str().ok_or_else(|| {
                    response_pending.set_reason("fetch-payload");
                    Error::empty()
                })?;
                if payload["request"]["url"].as_str() != Some(expected.as_str())
                    || payload["resourceType"].as_str() != Some("Document")
                    || response_pending.navigation.get().is_none()
                {
                    response_pending.set_reason("fetch-mismatch");
                    return Err(Error::empty());
                }
                let is_response = payload.get("responseStatusCode").is_some();
                if !is_response {
                    // Request stage: ensure the outgoing initial document carries
                    // the exact package-identity Referer before leaving the engine.
                    let mut headers = Vec::new();
                    let mut already_exact = false;
                    if let Some(map) = payload["request"]["headers"].as_object() {
                        for (name, value) in map {
                            let value = value.as_str().unwrap_or_default();
                            if name.eq_ignore_ascii_case("referer") {
                                if value == expected_referrer {
                                    already_exact = true;
                                }
                                continue;
                            }
                            headers.push(json!({"name": name, "value": value}));
                        }
                    }
                    let params = if already_exact {
                        json!({"requestId": id})
                    } else {
                        headers.push(json!({"name": "Referer", "value": expected_referrer}));
                        json!({"requestId": id, "headers": headers})
                    };
                    let pending = response_pending.clone();
                    let finish = response_finish.clone();
                    return view.CallDevToolsProtocolMethod(
                        windows::core::w!("Fetch.continueRequest"),
                        &HSTRING::from(params.to_string()),
                        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                            move |result, _| {
                                if result.is_err() {
                                    pending.set_reason("fetch-continue-req");
                                    pending.completed.set(Some(false));
                                    finish();
                                } else {
                                    pending.supplied.set(true);
                                    pending.observed.set(Some(true));
                                    finish();
                                }
                                Ok(())
                            },
                        )),
                    );
                }
                let status = payload["responseStatusCode"].as_u64().ok_or_else(|| {
                    response_pending.set_reason("fetch-status");
                    Error::empty()
                })?;
                let redirect = matches!(status, 301 | 302 | 303 | 307 | 308);
                let (method, params) = if redirect {
                    let reason = match status {
                        301 => "fetch-redirect-301",
                        302 => "fetch-redirect-302",
                        303 => "fetch-redirect-303",
                        307 => "fetch-redirect-307",
                        _ => "fetch-redirect-308",
                    };
                    response_pending.set_reason(reason);
                    response_pending.redirected.set(true);
                    response_pending.fetch_refused.set(true);
                    (
                        windows::core::w!("Fetch.failRequest"),
                        json!({"requestId":id,"errorReason":"Aborted"}),
                    )
                } else {
                    (
                        windows::core::w!("Fetch.continueResponse"),
                        json!({"requestId":id}),
                    )
                };
                let pending = response_pending.clone();
                let finish = response_finish.clone();
                view.CallDevToolsProtocolMethod(
                    method,
                    &HSTRING::from(params.to_string()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                        move |result, _| {
                            if result.is_err() {
                                pending.set_reason(if redirect {
                                    "fetch-fail"
                                } else {
                                    "fetch-continue"
                                });
                                pending.completed.set(Some(false));
                            }
                            if result.is_err() || redirect {
                                finish();
                            }
                            Ok(())
                        },
                    )),
                )
            })();
            if result.is_err() {
                response_pending.set_reason("fetch-error");
                response_pending.completed.set(Some(false));
                response_finish();
            }
            Ok(())
        })),
        &mut token,
    )?;

    let params = json!({"patterns": [
        {"urlPattern":destination,"resourceType":"Document","requestStage":"Request"},
        {"urlPattern":destination,"resourceType":"Document","requestStage":"Response"}
    ]});
    let destination = HSTRING::from(destination);
    let navigation = view.clone();
    view.CallDevToolsProtocolMethod(
        windows::core::w!("Fetch.enable"),
        &HSTRING::from(params.to_string()),
        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
            if result.is_err() {
                pending.set_reason("fetch-enable");
                pending.completed.set(Some(false));
                finish();
            } else if navigation.Navigate(&destination).is_err() {
                pending.set_reason("navigate");
                pending.completed.set(Some(false));
                finish();
            }
            Ok(())
        })),
    )
}

unsafe fn register_navigation(
    view: &ICoreWebView2,
    destination: &str,
    pending: Rc<Pending>,
    finish: Rc<dyn Fn()>,
) -> windows::core::Result<()> {
    let mut token = 0;
    let destination = destination.to_owned();
    let started = pending.clone();
    view.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let args = args.ok_or_else(Error::empty)?;
            // Cancel first so any failure while reading the request fails closed.
            args.SetCancel(true)?;
            let mut redirected = BOOL(0);
            args.IsRedirected(&mut redirected)?;
            let mut uri = PWSTR::null();
            args.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            if !redirected.as_bool() && started.navigation.get().is_none() && uri == destination {
                let mut id = 0;
                args.NavigationId(&mut id)?;
                started.navigation.set(Some(id));
                args.SetCancel(false)?;
            } else if redirected.as_bool() {
                started.set_reason("nav-redirect");
                started.redirected.set(true);
                finish();
            } else if started.verdict() == Some(true) {
                let mut user = BOOL(0);
                args.IsUserInitiated(&mut user)?;
                open_link(&uri, user);
            }
            Ok(())
        })),
        &mut token,
    )?;
    view.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            let args = args.ok_or_else(Error::empty)?;
            args.SetHandled(true)?;
            if pending.verdict() == Some(true) {
                let mut user = BOOL(0);
                args.IsUserInitiated(&mut user)?;
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                open_link(&take_pwstr(uri), user);
            }
            Ok(())
        })),
        &mut token,
    )?;
    view.cast::<ICoreWebView2_18>()?
        .add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                args.ok_or_else(Error::empty)?.SetCancel(true)
            })),
            &mut token,
        )
}

unsafe fn open_link(uri: &str, user: BOOL) {
    if user.as_bool() {
        if let Some(link) = Url::parse(uri).ok().as_ref().and_then(official_link) {
            ShellExecuteW(
                None,
                windows::core::w!("open"),
                &HSTRING::from(link.as_str()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
}

unsafe fn register_request(
    view: &ICoreWebView2,
    destination: &str,
    referrer: &str,
    pending: Rc<Pending>,
) -> windows::core::Result<()> {
    view.cast::<ICoreWebView2_22>()?
        .AddWebResourceRequestedFilterWithRequestSourceKinds(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
        )?;
    let destination = destination.to_owned();
    let referrer = referrer.to_owned();
    let mut token = 0;
    view.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let args = args.ok_or_else(Error::empty)?;
            let request = args.Request()?;
            let mut uri = PWSTR::null();
            request.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            let headers = request.Headers()?;
            if pending.navigation.get().is_some()
                && !pending.redirected.get()
                && !pending.supplied.get()
                && uri == destination
            {
                headers.SetHeader(HEADER, &HSTRING::from(&referrer))?;
                pending.supplied.set(true);
            } else if pending.supplied.get() {
                let mut present = BOOL(0);
                headers.Contains(HEADER, &mut present)?;
                if present.as_bool() && header_equals(&headers, &referrer)? {
                    if uri == destination {
                        pending.stripped_same.set(true);
                    } else {
                        pending.stripped_other.set(true);
                    }
                    headers.RemoveHeader(HEADER)?;
                }
            }
            Ok(())
        })),
        &mut token,
    )
}

unsafe fn register_verification(
    view: &ICoreWebView2,
    destination: &str,
    referrer: &str,
    pending: Rc<Pending>,
    finish: Rc<dyn Fn()>,
) -> windows::core::Result<()> {
    let destination = destination.to_owned();
    let referrer = referrer.to_owned();
    let mut token = 0;
    view.cast::<ICoreWebView2_2>()?
        .add_WebResourceResponseReceived(
            &WebResourceResponseReceivedEventHandler::create(Box::new(move |_, args| {
                if !pending.supplied.get() || pending.observed.get().is_some() {
                    return Ok(());
                }
                let request = args.ok_or_else(Error::empty)?.Request()?;
                let mut uri = PWSTR::null();
                request.Uri(&mut uri)?;
                if take_pwstr(uri) == destination {
                    let check = request
                        .Headers()
                        .map(|headers| {
                            classify_referer(
                                &headers,
                                &referrer,
                                pending.stripped_same.get(),
                                pending.stripped_other.get(),
                            )
                        })
                        .unwrap_or("referer-read-error");
                    let observed = check.is_empty();
                    if !observed {
                        pending.set_reason(check);
                    }
                    pending.observed.set(Some(observed));
                    finish();
                }
                Ok(())
            })),
            &mut token,
        )
}

unsafe fn classify_referer(
    headers: &ICoreWebView2HttpRequestHeaders,
    expected: &str,
    stripped_same: bool,
    stripped_other: bool,
) -> &'static str {
    let mut present = BOOL(0);
    if headers.Contains(HEADER, &mut present).is_err() {
        return "referer-read-error";
    }
    if !present.as_bool() {
        return if stripped_same {
            "referer-self-stripped"
        } else if stripped_other {
            "referer-other-stripped"
        } else {
            "referer-missing-by-engine"
        };
    }
    let mut value = PWSTR::null();
    if headers.GetHeader(HEADER, &mut value).is_err() {
        return "referer-read-error";
    }
    let actual = take_pwstr(value);
    if actual == expected {
        ""
    } else if actual.is_empty() {
        "referer-empty"
    } else if actual == expected.trim_end_matches('/') {
        "referer-noslash"
    } else if actual.eq_ignore_ascii_case(expected) {
        "referer-case"
    } else {
        "referer-differs"
    }
}

unsafe fn header_equals(
    headers: &ICoreWebView2HttpRequestHeaders,
    expected: &str,
) -> windows::core::Result<bool> {
    let mut value = PWSTR::null();
    headers.GetHeader(HEADER, &mut value)?;
    Ok(take_pwstr(value) == expected)
}

struct Lifetime {
    controller: ICoreWebView2Controller,
    player: WebviewWindow,
    active: Arc<AtomicBool>,
    closed: Cell<bool>,
}

unsafe fn install_lifetime_hook(
    hwnd: HWND,
    controller: &ICoreWebView2Controller,
    player: &WebviewWindow,
    active: Arc<AtomicBool>,
) -> windows::core::Result<()> {
    let data = Rc::into_raw(Rc::new(Lifetime {
        controller: controller.clone(),
        player: player.clone(),
        active,
        closed: Cell::new(false),
    }));
    if !SetWindowSubclass(hwnd, Some(on_window_message), 1, data as usize).as_bool() {
        drop(Rc::from_raw(data));
        return Err(Error::from_thread());
    }
    Ok(())
}

unsafe extern "system" fn on_window_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    // Keep an owned reference during calls that may dispatch nested messages.
    let pointer = data as *const Lifetime;
    Rc::increment_strong_count(pointer);
    let data = Rc::from_raw(pointer);
    if message == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(on_window_message), subclass);
        drop(Rc::from_raw(pointer));
    }
    let minimized = (message == WM_SYSCOMMAND && wparam.0 & 0xfff0 == SC_MINIMIZE as usize)
        || (message == WM_SIZE && wparam.0 == SIZE_MINIMIZED as usize);
    if (minimized
        || message == WM_CLOSE
        || message == WM_NCDESTROY
        || (message == WM_SHOWWINDOW && wparam.0 == 0))
        && !data.closed.replace(true)
    {
        data.active.store(false, Ordering::Release);
        let _ = data.controller.Close();
        if minimized || message == WM_SHOWWINDOW {
            let player = data.player.clone();
            defer(data.player.app_handle(), move || {
                let _ = player.destroy();
            });
        }
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}
