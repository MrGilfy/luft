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
    error::Error,
    sync::atomic::{AtomicBool, Ordering},
};

use luft_core::{
    Platform,
    navigation::{self, Decision, NavigationKind},
};
use tauri::{AppHandle, Window};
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
