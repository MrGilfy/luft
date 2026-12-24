//! Commands the UI WebView may call. The play WebViews cannot call anything (no IPC).

use std::path::PathBuf;

use luft_core::{
    Platform, Settings, Theme,
    adapter::{AccountError, VerifiedAccount},
    engine::{self, EngineError, EngineInfo},
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State, Window};

use crate::{play, state::AppState};

type CmdResult<T> = Result<T, String>;

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> CmdResult<Settings> {
    Ok(state.settings.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
pub fn settings_set(window: Window, state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let settings = settings.sanitized();
    settings
        .save(&state.paths.settings_file())
        .map_err(|e| e.to_string())?;
    apply_window_theme(&window, settings.ui.theme);
    *state.settings.lock().map_err(|e| e.to_string())? = settings.clone();
    // A newly chosen engine is picked up at once, not after the analysis' next 30 s wait.
    state.analysis.wake();
    Ok(settings)
}

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    config_dir: PathBuf,
    data_dir: PathBuf,
    /// Linux package, Flatpak or Windows: where Stockfish comes from, so the engine hints
    /// differ.
    install: engine::Install,
    /// Logical CPUs, the limit for engine threads and analysis processes.
    cores: u32,
}

/// Version and where settings and data live (shown in the settings).
#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        config_dir: state.paths.config_dir().to_owned(),
        data_dir: state.paths.data_dir().to_owned(),
        install: engine::install(),
        cores: luft_core::settings::cores(),
    }
}

/// A sound that could not be played, for the log: the page's own console is not kept anywhere.
#[tauri::command]
pub fn sound_failed(message: String) {
    eprintln!("[sound] {}", one_line(&message, 300));
}

/// Text from the page as a single line of at most `max` characters.
fn one_line(text: &str, max: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

/// Checks a username with one public request to the platform. Runs off the main thread;
/// the shared client serializes requests.
#[tauri::command]
pub async fn account_verify(
    state: State<'_, AppState>,
    platform: Platform,
    username: String,
) -> Result<VerifiedAccount, AccountError> {
    let http = state.http.clone();
    tauri::async_runtime::spawn_blocking(move || luft_adapters::adapter(platform, http).verify_user(&username))
        .await
        .map_err(|e| AccountError::Network(e.to_string()))?
}

/// Identifies the engine at `path`, or searches for one when `path` is empty.
#[tauri::command]
pub async fn engine_probe(path: Option<PathBuf>) -> Result<EngineInfo, EngineError> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = path.filter(|p| !p.as_os_str().is_empty()).or_else(engine::find).ok_or(EngineError::NotFound)?;
        engine::probe(&path, engine::PROBE_TIMEOUT)
    })
    .await
    .map_err(|e| EngineError::Start(e.to_string()))?
}

/// Window decorations (GTK header bar) follow the app theme; "System" follows the desktop.
pub fn apply_window_theme(window: &Window, theme: Theme) {
    let theme = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    if let Err(err) = window.set_theme(theme) {
        eprintln!("[ui] could not set the window theme: {err}");
    }
}

/// Shows the given platform's page in the play area, or hides all play WebViews (`null`).
#[tauri::command]
pub fn play_show(app: AppHandle, state: State<'_, AppState>, platform: Option<Platform>) {
    // No engine runs while a game can be in progress (rule 1): the live engine stops, the
    // exercise played on from a mistake too, the background analysis pauses.
    if platform.is_some() {
        state.live.stop(&app);
        state.play_on.stop();
    }
    state.analysis.set_play_visible(platform.is_some());
    play::on_main(&app, move || play::show(platform));
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The rectangle (logical px, relative to the window content) the UI reserves for the page.
#[tauri::command]
pub fn play_set_bounds(app: AppHandle, bounds: Bounds) {
    play::on_main(&app, move || play::set_bounds(bounds));
}

#[tauri::command]
pub fn play_back(app: AppHandle) {
    play::on_main(&app, play::go_back);
}

#[tauri::command]
pub fn play_reload(app: AppHandle) {
    play::on_main(&app, play::reload);
}

#[tauri::command]
pub fn play_home(app: AppHandle) {
    play::on_main(&app, play::go_home);
}

/// Full screen for the window (only Play offers it).
#[tauri::command]
pub fn play_fullscreen(app: AppHandle, on: bool) {
    play::on_main(&app, move || play::set_fullscreen(on));
}

/// The keyboard back to the page after a click on the play bar.
#[tauri::command]
pub fn play_focus(app: AppHandle) {
    play::on_main(&app, play::refocus);
}
