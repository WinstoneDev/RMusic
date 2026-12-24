use crate::navigation::{Navigation, Policy, NEUTRAL_TITLE};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tauri::{Manager, WebviewWindow, WindowEvent};
use url::Url;
use webview2_com::{
    take_pwstr, LaunchingExternalUriSchemeEventHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2_18},
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
};
use windows::{
    core::{Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HWND, RPC_E_CHANGED_MODE},
        Storage::Packaging::Appx::{GetCurrentPackageId, PACKAGE_ID},
        System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        },
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{SetWindowTextW, SW_SHOWNORMAL},
        },
    },
};

#[cfg(target_os = "windows")]
pub(crate) mod cred_store;
#[cfg(target_os = "windows")]
pub(crate) mod media_controls;
#[cfg(target_os = "windows")]
pub(crate) mod player;

pub const ACCOUNT_SUPPORTED: bool = true;

pub(crate) fn open_system_browser(url: &Url) -> Result<(), crate::auth::AuthError> {
    let address = HSTRING::from(url.as_str());
    // SAFETY: this worker owns the COM initialization and balances it on
    // the same thread. The shell receives a live, NUL-terminated URL string.
    unsafe {
        let com_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let should_uninit = match com_init {
            hr if hr.is_ok() => true,
            hr if hr == RPC_E_CHANGED_MODE => false,
            _ => return Err(crate::auth::AuthError::Io),
        };
        let result = ShellExecuteW(
            None,
            PCWSTR::null(),
            &address,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if should_uninit {
            CoUninitialize();
        }
        if result.0 as isize > 32 {
            Ok(())
        } else {
            Err(crate::auth::AuthError::Io)
        }
    }
}

pub(crate) fn current_package_name() -> Option<String> {
    let mut bytes = 0;
    // SAFETY: this call only asks Windows for the required size.
    if unsafe { GetCurrentPackageId(&mut bytes, None) } != ERROR_INSUFFICIENT_BUFFER
        || (bytes as usize) < std::mem::size_of::<PACKAGE_ID>()
    {
        return None;
    }

    let mut buffer =
        vec![PACKAGE_ID::default(); (bytes as usize).div_ceil(std::mem::size_of::<PACKAGE_ID>())];
    // SAFETY: the aligned buffer holds at least bytes bytes. A successful call
    // returns a header whose strings remain valid while the buffer is alive.
    unsafe {
        if GetCurrentPackageId(&mut bytes, Some(buffer.as_mut_ptr().cast())) != ERROR_SUCCESS {
            return None;
        }
        let name = buffer[0].name;
        if name.is_null() {
            return None;
        }
        let name = name.to_string().ok()?;
        valid_package_host(&name).then_some(name)
    }
}

fn valid_package_host(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 253
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'))
}

#[cfg(test)]
#[test]
fn package_host_validation() {
    assert!(valid_package_host("org.rmusic.studio"));
    assert!(valid_package_host("RMusic-Test.1"));
    assert!(!valid_package_host(""));
    assert!(!valid_package_host("org/rmusic"));
    assert!(!valid_package_host("org rmusic"));
    assert!(!valid_package_host(&"a".repeat(254)));
}

pub(crate) fn current_package_matches(expected_name: &str, expected_publisher: &str) -> bool {
    let mut bytes = 0;
    // SAFETY: this call only asks Windows for the required size.
    if unsafe { GetCurrentPackageId(&mut bytes, None) } != ERROR_INSUFFICIENT_BUFFER
        || (bytes as usize) < std::mem::size_of::<PACKAGE_ID>()
    {
        return false;
    }

    // PACKAGE_ID provides the alignment required by the returned header.
    let mut buffer =
        vec![PACKAGE_ID::default(); (bytes as usize).div_ceil(std::mem::size_of::<PACKAGE_ID>())];
    // SAFETY: the aligned buffer holds at least bytes bytes. A successful call
    // returns a header whose strings remain valid while the buffer is alive.
    unsafe {
        if GetCurrentPackageId(&mut bytes, Some(buffer.as_mut_ptr().cast())) != ERROR_SUCCESS {
            return false;
        }
        let package = &buffer[0];
        let name = package.name;
        let publisher = package.publisher;
        if name.is_null() || publisher.is_null() {
            return false;
        }
        match (name.to_string(), publisher.to_string()) {
            (Ok(name), Ok(publisher)) => {
                identity_matches((&name, &publisher), (expected_name, expected_publisher))
            }
            _ => false,
        }
    }
}

fn identity_matches(actual: (&str, &str), expected: (&str, &str)) -> bool {
    actual == expected
}

#[cfg(test)]
#[test]
fn package_identity_requires_both_fields() {
    let expected = ("org.rmusic.test", "CN=Test");
    assert!(identity_matches(expected, expected));
    assert!(!identity_matches(("org.other.test", "CN=Test"), expected));
    assert!(!identity_matches(("org.rmusic.test", "CN=Other"), expected));
}

struct Subscriptions {
    view: ICoreWebView2,
    start: i64,
    finish: Option<i64>,
    external: Option<(ICoreWebView2_18, i64)>,
}

impl Drop for Subscriptions {
    fn drop(&mut self) {
        // SAFETY: subscriptions are created and dropped on the WebView2 STA.
        unsafe {
            let _ = self.view.remove_NavigationStarting(self.start);
            if let Some(token) = self.finish {
                let _ = self.view.remove_NavigationCompleted(token);
            }
            if let Some((view, token)) = &self.external {
                let _ = view.remove_LaunchingExternalUriScheme(*token);
            }
        }
    }
}

thread_local! {
    static SUBSCRIPTIONS: RefCell<Option<Subscriptions>> = const { RefCell::new(None) };
}

fn title(hwnd: HWND, value: &str) -> windows::core::Result<()> {
    // SAFETY: HWND belongs to the live Tauri window on this UI thread;
    // HSTRING provides a valid, terminated UTF-16 string for the synchronous call.
    unsafe { SetWindowTextW(hwnd, &HSTRING::from(value)) }
}

pub fn install(
    window: &WebviewWindow,
    policy: Policy,
    ready: Arc<AtomicBool>,
    destination: Url,
) -> tauri::Result<()> {
    window.on_window_event(|event| {
        if matches!(
            event,
            WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed
        ) {
            SUBSCRIPTIONS.with(|subscriptions| {
                subscriptions.borrow_mut().take();
            });
        }
    });
    let owner = window.clone();
    window.with_webview(move |platform| {
        // SAFETY: with_webview executes on the UI thread and provides a live,
        // version-matched WebView2 controller.
        let result = unsafe { platform.controller().CoreWebView2() }.and_then(|view| {
            let hwnd = owner.hwnd().map_err(|_| {
                windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005u32 as i32))
            })?;
            register(&owner, hwnd, view, policy, ready, destination)
        });
        if result.is_err() {
            eprintln!("Impossible d’installer le suivi de navigation.");
            owner.app_handle().exit(1);
        }
    })
}

fn register(
    window: &WebviewWindow,
    hwnd: HWND,
    view: ICoreWebView2,
    policy: Policy,
    ready: Arc<AtomicBool>,
    destination: Url,
) -> windows::core::Result<()> {
    let state = Rc::new(RefCell::new(Navigation::default()));
    let start_state = state.clone();
    let start_policy = policy.clone();
    let start_window = window.clone();
    let start_ready = ready.clone();
    let mut start = 0;
    // SAFETY: the WebView2 and callback arguments remain on the same STA.
    // Returned PWSTR pointers are transferred to take_pwstr immediately.
    unsafe {
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                start_state.borrow_mut().invalidate();
                let neutral = title(hwnd, NEUTRAL_TITLE);
                let Some(args) = args else {
                    let _ = start_window.destroy();
                    return Ok(());
                };
                if neutral.is_err() {
                    let _ = args.SetCancel(true);
                    let _ = start_window.destroy();
                    return Ok(());
                }
                let mut id = 0;
                let mut cancelled = BOOL(0);
                let mut uri = PWSTR::null();
                let allowed = (|| {
                    args.NavigationId(&mut id).ok()?;
                    args.Cancel(&mut cancelled).ok()?;
                    args.Uri(&mut uri).ok()?;
                    let url = Url::parse(&take_pwstr(uri)).ok()?;
                    if cancelled.as_bool()
                        || !start_ready.load(Ordering::Acquire)
                        || !start_policy.allows(&url)
                    {
                        return None;
                    }
                    Some(url.origin())
                })();
                if allowed.is_none() && args.SetCancel(true).is_err() {
                    let _ = start_window.destroy();
                }
                start_state.borrow_mut().start(id, allowed);
                Ok(())
            })),
            &mut start,
        )?;
    }
    let mut subscriptions = Subscriptions {
        view: view.clone(),
        start,
        finish: None,
        external: None,
    };
    let finish_window = window.clone();
    let mut finish = 0;
    // SAFETY: same STA and live event objects as in the start handler.
    // No URL is retained; only a validated origin can update the native title.
    unsafe {
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let Some(args) = args else {
                    state.borrow_mut().invalidate();
                    return Ok(());
                };
                let mut id = 0;
                if args.NavigationId(&mut id).is_err() {
                    state.borrow_mut().invalidate();
                    return Ok(());
                }
                let mut success = BOOL(0);
                let succeeded = args.IsSuccess(&mut success).is_ok() && success.as_bool();
                let source = sender.and_then(|sender| {
                    let mut uri = PWSTR::null();
                    sender.Source(&mut uri).ok()?;
                    Url::parse(&take_pwstr(uri)).ok()
                });
                let confirmed = state
                    .borrow_mut()
                    .finish(id, succeeded, source.as_ref(), &policy);
                if let Some(host) = confirmed {
                    if title(hwnd, &format!("RMusic — {host}")).is_err() {
                        let _ = finish_window.destroy();
                    }
                }
                Ok(())
            })),
            &mut finish,
        )?;
    }
    subscriptions.finish = Some(finish);
    let external = view.cast::<ICoreWebView2_18>()?;
    let mut external_token = 0;
    let external_window = window.clone();
    // SAFETY: the interface and event arguments live on this STA. Cancel any
    // OS scheme request, including requests originating from inner frames.
    unsafe {
        external.add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
                if args.is_none_or(|args| args.SetCancel(true).is_err()) {
                    let _ = external_window.destroy();
                }
                Ok(())
            })),
            &mut external_token,
        )?;
    }
    subscriptions.external = Some((external, external_token));
    SUBSCRIPTIONS.with(|slot| *slot.borrow_mut() = Some(subscriptions));
    ready.store(true, Ordering::Release);
    // SAFETY: the view is live, both handlers are installed and destination
    // is the fixed home URL (or the explicit test fixture).
    unsafe { view.Navigate(&HSTRING::from(destination.as_str())) }
}
