//! Rule 2 self-test build (Cargo feature `rule2-selftest`), never shipped
//! (docs/fair-play.md, rule 2; on Linux and Windows).
//!
//! - A tiny server on 127.0.0.1 serves one test page (`selftest.html`), which checks from
//!   inside whether anything was put into it and only shows the result.
//! - The play WebViews start on that page instead of chess.com or Lichess, built through
//!   exactly the same `play::build` path; their data folders are the test build's own.
//! - Cross-check: the same page in a Tauri WebView of its own window must show FAIL (Tauri puts
//!   its objects into every WebView it creates), which shows the test can see an injection.
//! - All folders are in a temporary directory, never the user's settings, games or logins.
//! - On Windows every view also gets a WebView2 `WebMessageReceived` handler that only logs:
//!   the page posts a test message, and a play view (channel switched off) must receive nothing,
//!   while the cross-check view must receive it. WebView2 runtime 158 lets `postMessage` return
//!   without throwing even with the channel off, against Microsoft's documentation, so receipt is
//!   what the test decides on (second Windows VM test, 2026-12-10). Luft itself never has such a
//!   handler on a play view (rule 2).

use std::{
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::OnceLock,
    thread,
};

use luft_core::{AppPaths, Platform};
use tauri::{App, LogicalSize, WebviewUrl, webview::WebviewBuilder, window::WindowBuilder};

const PAGE: &str = include_str!("selftest.html");

static URL: OnceLock<String> = OnceLock::new();

/// The test build's own folders, apart from the user's.
pub fn paths() -> AppPaths {
    let root = dir();
    AppPaths::with_dirs(root.join("config"), root.join("data"))
}

fn dir() -> PathBuf {
    std::env::temp_dir().join("luft-rule2-selftest")
}

/// The test page's address, once the server runs.
pub fn url() -> Option<&'static str> {
    URL.get().map(String::as_str)
}

/// Serves the page on a free local port, then opens the cross-check window.
pub fn start(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://127.0.0.1:{}/", listener.local_addr()?.port());
    eprintln!("[selftest] test page: {url}  (open it in a normal browser to compare)");
    let _ = URL.set(url.clone());
    thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            let mut request = [0u8; 2048];
            let n = stream.read(&mut request).unwrap_or(0);
            if n == 0 {
                // The browser opened a connection in advance (preconnect) and closed it unused.
                eprintln!("[selftest] connection closed without a request (browser preconnect)");
                continue;
            }
            let line = String::from_utf8_lossy(&request[..n]);
            eprintln!("[selftest] request: {}", line.lines().next().unwrap_or(""));
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                PAGE.len()
            );
            let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(PAGE.as_bytes()));
        }
    });

    eprintln!("[selftest] opening the cross-check window");
    let window = WindowBuilder::new(app, "crosscheck")
        .title("Cross-check: the same page in a Tauri WebView (must show FAIL)")
        .inner_size(760.0, 760.0)
        .build()?;
    let _view = window.add_child(
        WebviewBuilder::new("crosscheck-view", WebviewUrl::External(url.parse()?))
            .data_directory(dir().join("crosscheck")),
        tauri::LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(760.0, 760.0),
    )?;
    eprintln!("[selftest] cross-check WebView created");
    #[cfg(windows)]
    _view.with_webview(|platform| {
        // SAFETY: COM call on the controller Tauri created, on the main thread that owns it.
        match unsafe { platform.controller().CoreWebView2() } {
            Ok(webview) => {
                if let Err(err) = watch_web_messages(&webview, "crosscheck") {
                    eprintln!("[selftest:crosscheck] could not listen for web messages: {err}");
                }
            }
            Err(err) => eprintln!("[selftest:crosscheck] no WebView2 object: {err}"),
        }
    })?;

    // For checking without clicking through the UI (e.g. on a headless display):
    // `LUFT_SELFTEST_SHOW=chesscom` or `lichess` opens that play view at once, through the same
    // `play::show` → `play::build` path as the Play screen.
    let show = std::env::var("LUFT_SELFTEST_SHOW").ok();
    if let Some(platform) = [Platform::Chesscom, Platform::Lichess].into_iter().find(|p| show.as_deref() == Some(p.id())) {
        crate::play::set_bounds(crate::commands::Bounds { x: 0.0, y: 0.0, width: 900.0, height: 760.0 });
        crate::play::show(Some(platform));
    }
    Ok(())
}

/// The message the test page posts (`selftest.html`).
#[cfg(windows)]
const TEST_MESSAGE: &str = "rule 2 self-test";

/// Logs every web message `webview` receives; registers nothing else. Test build only.
#[cfg(windows)]
pub fn watch_web_messages(
    webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    view: &'static str,
) -> Result<(), Box<dyn std::error::Error>> {
    use webview2_com::{WebMessageReceivedEventHandler, take_pwstr};

    let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
        let text = match args {
            Some(args) => {
                let mut message = Default::default();
                // SAFETY: COM call on the event arguments WebView2 passed to this handler.
                match unsafe { args.TryGetWebMessageAsString(&mut message) } {
                    Ok(()) => take_pwstr(message),
                    Err(err) => format!("(not a string: {err})"),
                }
            }
            None => String::new(),
        };
        let what = if text == TEST_MESSAGE { "the test page's message" } else { "another message" };
        eprintln!("[selftest:{view}] WEB MESSAGE RECEIVED: {what}, {} characters", text.chars().count());
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: COM call on the WebView2 object of this view, on the main thread that owns it.
    unsafe { webview.add_WebMessageReceived(&handler, &mut token)? };
    eprintln!("[selftest:{view}] listening for web messages (self-test only)");
    Ok(())
}
