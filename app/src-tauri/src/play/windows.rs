//! Windows (WebView2) specifics of the play WebViews.
//!
//! WebView2's navigation callback in wry has no navigation type, so every main-frame
//! navigation is treated like a redirect (stays) unless it is blocked; foreign links opened
//! in new windows go to the system browser.
//!
//! Rule 2 on WebView2 (docs/fair-play.md): wry adds a script to a page only for an
//! IPC handler or initialization scripts, and intercepts requests only for custom protocols;
//! the play views use none of them. WebView2 itself gives every page `window.chrome.webview`
//! (`postMessage` to the host). Nothing listens to it, and it is switched off here as well, so
//! a page cannot send anything to the app at all.
//!
//! The switch applies only to documents loaded after it (Microsoft: "used when loading a new
//! HTML document"), and wry navigates to a builder URL inside `build_as_child`. So the view is
//! built without a URL, the channel is switched off, and only then is the start page loaded
//! (second Windows VM test, 2026-12-10: with the URL in the builder the first page could still
//! post).

use std::{
    cell::Cell,
    error::Error,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

use luft_core::{
    Platform,
    navigation::{self, Decision, NavigationKind},
};
use tauri::{AppHandle, Window};
use webview2_com::{
    ContentLoadingEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, take_pwstr,
};
use wry::{NewWindowResponse, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

/// wry's defaults without `msSmartScreenProtection`: Microsoft Defender SmartScreen stays on
/// for pages and downloads in the play views, as in a browser. The other two only hide Edge's
/// mini menu and PDF bar.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI";

pub fn build(
    builder: WebViewBuilder<'_>,
    window: &Window,
    platform: Platform,
    start_url: &str,
    app: AppHandle,
) -> Result<wry::WebView, Box<dyn Error>> {
    let watching = app.clone();
    let first = AtomicBool::new(true);
    let view = builder
        .with_additional_browser_args(BROWSER_ARGS)
        .with_navigation_handler(move |url| {
            if first.swap(false, Ordering::Relaxed) {
                // Host only (rule 2): the first navigation WebView2 reports for this view.
                eprintln!(
                    "[play:{}] first navigation: {}",
                    platform.id(),
                    navigation::host_of(&url).unwrap_or("(no host)")
                );
            }
            navigation::decide(platform, NavigationKind::Other, &url) != Decision::Block
        })
        .with_new_window_req_handler(move |url, _features| {
            match navigation::decide(platform, NavigationKind::LinkClick, &url) {
                Decision::Stay => NewWindowResponse::Allow,
                Decision::OpenExternally => {
                    super::open_external(&app, platform, &url);
                    NewWindowResponse::Deny
                }
                Decision::Block => NewWindowResponse::Deny,
            }
        })
        .build_as_child(window)?;
    disable_web_messages(&view, platform)?;
    watch_reachable(&view, platform, watching)?;
    // Rule 2 self-test only: log whether a web message arrives despite the channel being off.
    #[cfg(feature = "rule2-selftest")]
    crate::selftest::watch_web_messages(&view.webview(), platform.id())?;
    eprintln!(
        "[play:{}] before loading: IsWebMessageEnabled={}; loading the start page {start_url}",
        platform.id(),
        web_messages(&view)
    );
    view.load_url(start_url)?;
    Ok(view)
}

/// Turns off `window.chrome.webview.postMessage`: afterwards it throws in the page.
/// <https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings#put_iswebmessageenabled>
fn disable_web_messages(view: &wry::WebView, platform: Platform) -> Result<(), Box<dyn Error>> {
    let before = web_messages(view);
    // SAFETY: COM calls on the WebView2 object wry created, on the main thread that owns it.
    unsafe {
        let settings = view.webview().Settings()?;
        settings.SetIsWebMessageEnabled(false)?;
    }
    eprintln!(
        "[play:{}] IsWebMessageEnabled before={before} after={}",
        platform.id(),
        web_messages(view)
    );
    Ok(())
}

/// Tells `play` when a page cannot be reached at all, and when one arrives. WebView2 reports both
/// for the navigation (its number, success, the kind of error); the page itself is not touched.
/// Its own error page stays switched on for every other failure (a certificate, a broken
/// download); for these it lies hidden under our interface.
fn watch_reachable(view: &wry::WebView, platform: Platform, app: AppHandle) -> Result<(), Box<dyn Error>> {
    let webview = view.webview();
    // The last navigation that brought a real page: if it fails later on, the page stays.
    let arrived = Rc::new(Cell::new(None::<u64>));

    let (last, handle) = (arrived.clone(), app.clone());
    let loading = ContentLoadingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let (mut error_page, mut id) = (Default::default(), 0u64);
        // SAFETY: COM calls on the event arguments WebView2 passed to this handler.
        unsafe {
            args.IsErrorPage(&mut error_page)?;
            args.NavigationId(&mut id)?;
        }
        if !error_page.as_bool() {
            last.set(Some(id));
            super::on_main(&handle, move || super::arrived(platform));
        }
        Ok(())
    }));
    let completed = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
        let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
        let (mut success, mut id) = (Default::default(), 0u64);
        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
        // SAFETY: as above.
        unsafe {
            args.IsSuccess(&mut success)?;
            args.NavigationId(&mut id)?;
            args.WebErrorStatus(&mut status)?;
        }
        if success.as_bool() || arrived.get() == Some(id) || !is_unreachable(status) {
            return Ok(());
        }
        // The address of the navigation that failed, as an address bar shows it.
        let mut source = Default::default();
        // SAFETY: a COM call on the view that sent the event, on the main thread that owns it.
        unsafe { sender.Source(&mut source)? };
        let url = take_pwstr(source);
        super::on_main(&app, move || super::unreachable(platform, url));
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: COM calls on the WebView2 object wry created, on the main thread that owns it.
    unsafe {
        webview.add_ContentLoading(&loading, &mut token)?;
        webview.add_NavigationCompleted(&completed, &mut token)?;
    }
    Ok(())
}

/// No network, no such address, nobody answers there, or no answer in time.
fn is_unreachable(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> bool {
    [
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
        COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET,
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
    ]
    .contains(&status)
}

/// The view's current `IsWebMessageEnabled`, for the log: `true`, `false` or the error.
fn web_messages(view: &wry::WebView) -> String {
    let mut value: i32 = 0;
    // SAFETY: as above; `BOOL` is a transparent `i32`.
    let result = unsafe {
        view.webview()
            .Settings()
            .and_then(|settings| settings.IsWebMessageEnabled((&mut value as *mut i32).cast()))
    };
    match result {
        Ok(()) => (value != 0).to_string(),
        Err(err) => format!("unknown ({err})"),
    }
}

pub fn go_back(view: &wry::WebView) {
    // SAFETY: as above.
    unsafe {
        let _ = view.webview().GoBack();
    }
}
