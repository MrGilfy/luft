//! Play WebViews for chess.com and Lichess.
//!
//! Hard rule (docs/fair-play.md, rule 2): these are plain browser views.
//! - built directly with wry: no IPC handler, no initialization scripts, no `evaluate_script`,
//!   no devtools; Tauri never touches them, so it injects nothing
//! - nothing is read from the page; the navigation policy sees only target URLs (like an
//!   address bar), and only host names are ever logged
//! - when a page cannot be reached at all, the view is hidden and our own interface says so
//!   (`unreachable`); nothing is put into the view
//!
//! One WebView per platform, each with its own data directory (separate sessions). Both stay
//! alive once opened, so a running game survives switching; only the visible one is shown.
//! Everything here runs on the main thread (GTK / Win32), hence the thread-local state.

use std::{
    cell::RefCell,
    collections::HashMap,
    error::Error,
    fs,
    path::Path,
    sync::{OnceLock, mpsc},
    thread,
    time::Instant,
};

use luft_core::{AppPaths, Platform, navigation};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Window};
use wry::{
    Rect, WebContext, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

use crate::commands::Bounds;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

struct Slot {
    // Order matters: the view is dropped before its context.
    view: WebView,
    _context: WebContext,
    /// The address that could not be reached (`unreachable`): the view is hidden and our own
    /// interface says so instead. Only kept to try it again, never logged or stored.
    unreachable: Option<String>,
    /// A page has been shown in this view before (only then Linux has one to go back to).
    #[cfg(target_os = "linux")]
    opened: bool,
}

struct State {
    app: AppHandle,
    paths: AppPaths,
    #[cfg(target_os = "linux")]
    container: gtk::Fixed,
    #[cfg(windows)]
    window: Window,
    slots: HashMap<Platform, Slot>,
    active: Option<Platform>,
    /// The UI shows the play screen.
    visible: bool,
    /// The window is in full screen (only ever from Play).
    fullscreen: bool,
    bounds: Option<Bounds>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state(f: impl FnOnce(&mut State)) {
    STATE.with_borrow_mut(|state| match state.as_mut() {
        Some(state) => f(state),
        None => eprintln!("[play] not initialized"),
    });
}

type Task = Box<dyn FnOnce() + Send>;

/// Tasks for the main thread, in the order they were given (see `on_main`).
static TASKS: OnceLock<mpsc::Sender<Task>> = OnceLock::new();

/// Runs `f` on the main thread, where GTK and wry objects live, always later from the event
/// loop and in the order of the calls.
///
/// Never directly: Tauri runs synchronous commands on the main thread, on Windows inside
/// WebView2's request handler of our UI, and `run_on_main_thread` called there runs `f` at once.
/// Creating a play WebView there hangs for good: wry waits for WebView2 to report the new
/// controller, and WebView2 reports nothing while its own handler still runs (wry issue #583;
/// found in the first Windows VM test, 2026-12-10). A forwarding thread hands every task to the
/// event loop instead (`run_on_main_thread` from another thread posts an event), one after
/// another, so `set_bounds` and `show` keep their order.
pub fn on_main(app: &AppHandle, f: impl FnOnce() + Send + 'static) {
    let tasks = TASKS.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Task>();
        let app = app.clone();
        thread::Builder::new()
            .name("play-main".into())
            .spawn(move || {
                for task in rx {
                    if let Err(err) = app.run_on_main_thread(task) {
                        eprintln!("[play] could not switch to the main thread: {err}");
                    }
                }
            })
            .expect("could not start the play forwarding thread");
        tx
    });
    if tasks.send(Box::new(f)).is_err() {
        eprintln!("[play] the forwarding thread has stopped");
    }
}

pub fn init(app: AppHandle, window: &Window, paths: AppPaths) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    let container = linux::find_container(window)?;
    #[cfg(not(target_os = "linux"))]
    let _ = window;

    STATE.set(Some(State {
        app,
        paths,
        #[cfg(target_os = "linux")]
        container,
        #[cfg(windows)]
        window: window.clone(),
        slots: HashMap::new(),
        active: None,
        visible: false,
        fullscreen: false,
        bounds: None,
    }));
    Ok(())
}

/// Memory experiment switch, for measuring only: `LUFT_PLAY_MEMORY=lean` gives the play
/// WebViews the cache model `DOCUMENT_BROWSER` and turns their back-forward cache off.
/// The default stays WebKit's until a measurement shows a clear gain.
pub fn lean_memory() -> bool {
    std::env::var("LUFT_PLAY_MEMORY").is_ok_and(|v| v == "lean")
}

fn rect(bounds: Bounds) -> Rect {
    Rect {
        position: LogicalPosition::new(bounds.x, bounds.y).into(),
        size: LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)).into(),
    }
}

/// Puts every view at the reserved area and shows at most the active one.
fn apply(state: &State) {
    for (platform, slot) in &state.slots {
        if let Some(bounds) = state.bounds {
            let _ = slot.view.set_bounds(rect(bounds));
        }
        let show = state.visible
            && state.bounds.is_some()
            && state.active == Some(*platform)
            && slot.unreachable.is_none();
        let _ = slot.view.set_visible(show);
    }
}

pub fn show(platform: Option<Platform>) {
    eprintln!("[play] show {}", platform.map_or("nothing", |p| p.id()));
    with_state(|state| {
        match platform {
            None => state.visible = false,
            Some(platform) => {
                if !state.slots.contains_key(&platform) {
                    match build(state, platform) {
                        Ok(slot) => {
                            state.slots.insert(platform, slot);
                        }
                        Err(err) => {
                            eprintln!("[play:{}] could not create the WebView: {err}", platform.id());
                            return;
                        }
                    }
                }
                state.active = Some(platform);
                state.visible = true;
            }
        }
        apply(state);
        focus(state);
        if let Some(platform) = platform {
            tell_reachable(state, platform);
        }
    });
}

/// Keyboard focus follows what is visible: the page while it is shown, otherwise our UI.
fn focus(state: &State) {
    let shown = state.visible && state.bounds.is_some();
    match state.active.filter(|_| shown).and_then(|p| state.slots.get(&p)).filter(|s| s.unreachable.is_none()) {
        Some(slot) => {
            let _ = slot.view.focus();
        }
        None => {
            if let Some(ui) = state.app.get_webview("ui") {
                let _ = ui.set_focus();
            }
        }
    }
}

/// Gives the keyboard back to the page after a click on the play bar (our UI took the focus).
pub fn refocus() {
    with_state(|state| focus(state));
}

/// Full screen for the window, from Play only (the UI hides the sidebar with it). Only the
/// window changes; the page follows through the area's new bounds like on any resize.
pub fn set_fullscreen(on: bool) {
    with_state(|state| {
        state.fullscreen = on;
        match state.app.get_window("main") {
            Some(window) => {
                if let Err(err) = window.set_fullscreen(on) {
                    eprintln!("[play] could not change full screen: {err}");
                }
            }
            None => eprintln!("[play] no main window"),
        }
        focus(state);
    });
}

/// What the app's own keys may do now (see `crate::shortcuts`): they are taken only while the
/// play screen is shown, and Esc only in full screen. Main thread only.
pub fn keys() -> (bool, bool) {
    STATE.with_borrow(|state| state.as_ref().map_or((false, false), |s| (s.visible, s.visible && s.fullscreen)))
}

/// The window left or entered full screen by itself (the window manager): keep the flag true.
pub fn fullscreen_changed(on: bool) {
    with_state(|state| state.fullscreen = on);
}

pub fn set_bounds(bounds: Bounds) {
    #[cfg(debug_assertions)]
    eprintln!(
        "[play] area x={:.0} y={:.0} w={:.0} h={:.0}",
        bounds.x, bounds.y, bounds.width, bounds.height
    );
    with_state(|state| {
        state.bounds = Some(bounds);
        apply(state);
    });
}


fn with_active(f: impl FnOnce(Platform, &WebView)) {
    with_state(|state| {
        if let Some(platform) = state.active
            && let Some(slot) = state.slots.get(&platform)
        {
            f(platform, &slot.view);
        }
    });
}

/// The page at `url` could not be reached at all: no network, no such address, no answer.
/// Reported by the web view itself (`linux.rs`, `windows.rs`); the view is hidden and our own
/// interface takes its place until a page loads.
fn unreachable(platform: Platform, url: String) {
    eprintln!("[play:{}] cannot reach {}", platform.id(), navigation::host_of(&url).unwrap_or("(no host)"));
    with_state(|state| {
        let Some(slot) = state.slots.get_mut(&platform) else { return };
        slot.unreachable = Some(url);
        reachable_changed(state, platform);
    });
}

/// A page arrived in the view: it is shown again, if it was hidden.
fn arrived(platform: Platform) {
    with_state(|state| {
        let Some(slot) = state.slots.get_mut(&platform) else { return };
        #[cfg(target_os = "linux")]
        {
            slot.opened = true;
        }
        if slot.unreachable.take().is_some() {
            reachable_changed(state, platform);
        }
    });
}

fn reachable_changed(state: &State, platform: Platform) {
    apply(state);
    // The keyboard moves only when this is what the user looks at.
    if state.visible && state.active == Some(platform) {
        focus(state);
    }
    tell_reachable(state, platform);
}

#[derive(Clone, Serialize)]
struct ReachableEvent {
    platform: Platform,
    reachable: bool,
}

fn tell_reachable(state: &State, platform: Platform) {
    if let Some(slot) = state.slots.get(&platform) {
        let _ = state.app.emit("play-reachable", ReachableEvent { platform, reachable: slot.unreachable.is_none() });
    }
}

pub fn go_back() {
    // On Linux a page that could not be reached never replaced the one before it: going back
    // only shows that one again. WebView2 puts its error page in between and goes back itself.
    #[cfg(target_os = "linux")]
    {
        let mut shown_again = None;
        with_state(|state| {
            if let Some(platform) = state.active
                && let Some(slot) = state.slots.get_mut(&platform)
                && slot.unreachable.is_some()
            {
                shown_again = Some(platform);
                if slot.opened {
                    linux::stop(&slot.view);
                    slot.unreachable = None;
                }
                reachable_changed(state, platform);
            }
        });
        if shown_again.is_some() {
            return;
        }
    }
    with_active(|_, view| {
        #[cfg(target_os = "linux")]
        linux::go_back(view);
        #[cfg(windows)]
        windows::go_back(view);
    });
}

/// Loads the page again; one that could not be reached is tried again at its address.
pub fn reload() {
    with_state(|state| {
        let Some(slot) = state.active.and_then(|platform| state.slots.get(&platform)) else { return };
        let _ = match &slot.unreachable {
            Some(url) => slot.view.load_url(url),
            None => slot.view.reload(),
        };
    });
}

/// Loads a page of the platform (a finished game) in its play WebView, creating the view if
/// needed. Showing it is up to the UI (it switches to the play screen). The URL must belong to
/// the platform itself.
pub fn load(platform: Platform, url: String) {
    if !navigation::host_of(&url).is_some_and(|host| {
        platform.own_domains().iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
    }) || !url.starts_with("https://")
    {
        eprintln!("[play:{}] refusing to load a foreign URL", platform.id());
        return;
    }
    with_state(|state| {
        if !state.slots.contains_key(&platform) {
            match build(state, platform) {
                Ok(slot) => {
                    state.slots.insert(platform, slot);
                }
                Err(err) => {
                    eprintln!("[play:{}] could not create the WebView: {err}", platform.id());
                    return;
                }
            }
        }
        if let Some(slot) = state.slots.get(&platform) {
            let _ = slot.view.load_url(&url);
        }
        apply(state);
    });
}

pub fn go_home() {
    with_active(|platform, view| {
        let _ = view.load_url(platform.home_url());
    });
}

/// Where a play view starts: the platform's home page; in the rule 2 self-test build the local
/// test page, through this very same path (`selftest.rs`).
fn start_url(platform: Platform) -> &'static str {
    #[cfg(feature = "rule2-selftest")]
    if let Some(url) = crate::selftest::url() {
        return url;
    }
    platform.home_url()
}

fn build(state: &State, platform: Platform) -> Result<Slot, Box<dyn Error>> {
    let dir = state.paths.webview_data_dir(platform);
    fs::create_dir_all(&dir)?;
    let mut context = WebContext::new(Some(dir));

    let started = state.app.clone();
    let completed = state.app.clone();
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_visible(false)
        .with_bounds(state.bounds.map(rect).unwrap_or(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(1.0, 1.0).into(),
        }))
        .with_devtools(false)
        // Without a handler WebKit would save into the working directory. wry puts files into
        // the user's download folder and numbers duplicates.
        .with_download_started_handler(move |_url, path| {
            notify_download(&started, platform, DownloadStatus::Started, path);
            true
        })
        .with_download_completed_handler(move |_url, path, success| {
            let status = if success { DownloadStatus::Finished } else { DownloadStatus::Failed };
            match path {
                Some(path) => notify_download(&completed, platform, status, &path),
                None => notify_download(&completed, platform, status, Path::new("")),
            }
        });

    eprintln!("[play:{}] creating the WebView", platform.id());
    let started_at = Instant::now();
    #[cfg(target_os = "linux")]
    let view = linux::build(builder.with_url(start_url(platform)), &state.container, platform, state.app.clone())?;
    // Windows loads the start page itself, after switching off WebView2's message channel.
    #[cfg(windows)]
    let view = windows::build(builder, &state.window, platform, start_url(platform), state.app.clone())?;

    eprintln!(
        "[play:{}] WebView created in {} ms{}",
        platform.id(),
        started_at.elapsed().as_millis(),
        if lean_memory() { " (memory experiment: lean)" } else { "" }
    );
    Ok(Slot {
        view,
        _context: context,
        unreachable: None,
        #[cfg(target_os = "linux")]
        opened: false,
    })
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum DownloadStatus {
    Started,
    Finished,
    Failed,
}

#[derive(Clone, Serialize)]
struct DownloadEvent {
    platform: Platform,
    status: DownloadStatus,
    file: String,
}

fn notify_download(app: &AppHandle, platform: Platform, status: DownloadStatus, path: &Path) {
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let _ = app.emit("play-download", DownloadEvent { platform, status, file });
}

#[derive(Clone, Serialize)]
struct ExternalEvent {
    platform: Platform,
    host: String,
}

/// Opens a link in the system browser (or mail client) and tells the UI which host it was.
fn open_external(app: &AppHandle, platform: Platform, url: &str) {
    use tauri_plugin_opener::OpenerExt;

    let host = navigation::host_of(url).unwrap_or("").to_owned();
    eprintln!("[play:{}] opening externally: {host}", platform.id());
    if let Err(err) = app.opener().open_url(url, None::<&str>) {
        eprintln!("[play:{}] could not open the system browser: {err}", platform.id());
        return;
    }
    let _ = app.emit("play-external", ExternalEvent { platform, host });
}
