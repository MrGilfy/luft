//! The update hint, Windows only: a few seconds after the start the interface asks whether a
//! newer release of Luft is out. GitHub is asked at most once a day (the answer is kept for the
//! other starts of that day). Nothing is asked until the user agreed (on the welcome screen or
//! in Settings), and never in the Flatpak or a Linux package. The hint links to the release page; nothing is downloaded or installed.

use std::sync::Mutex;

use luft_core::{
    engine::{self, Install},
    update::{self, CheckState, Version},
};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::state::AppState;

/// A newer release: its version and its page.
#[derive(Clone, Debug, Serialize)]
pub struct UpdateInfo {
    version: String,
    url: String,
}

/// One check at a time (the start and the switch in Settings could ask together).
static CHECKING: Mutex<()> = Mutex::new(());

/// Whether this installation checks at all: only on Windows, and only after the user agreed.
fn enabled(state: &AppState) -> bool {
    engine::install() == Install::Windows && state.settings.lock().is_ok_and(|s| s.updates.on())
}

/// The newer release, if there is one. Asks GitHub only when a day has passed since the last
/// check; a failed check counts too, so a computer without network does not ask on every start.
#[tauri::command]
pub async fn update_check(state: State<'_, AppState>) -> Result<Option<UpdateInfo>, String> {
    if !enabled(&state) {
        return Ok(None);
    }
    let file = state.paths.update_check_file();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = CHECKING.lock().unwrap_or_else(|e| e.into_inner());
        let mut check = CheckState::load(&file);
        let now = update::now();
        if update::due(check.checked_at, now) {
            let host = "api.github.com";
            match luft_adapters::update::latest_release(update::LATEST_RELEASE_API) {
                Ok(tag) => {
                    eprintln!("[update] {host}: {}", if tag.is_some() { "latest release read" } else { "no release" });
                    check.latest = tag;
                }
                Err(luft_adapters::update::CheckError::NoAnswer) => eprintln!("[update] {host}: no answer"),
                Err(luft_adapters::update::CheckError::Status(status)) => eprintln!("[update] {host}: status {status}"),
            }
            check.checked_at = Some(now);
            if let Err(err) = check.save(&file) {
                eprintln!("[update] could not keep the check: {err}");
            }
        }
        Ok(check.latest.as_deref().and_then(|tag| update::newer(tag, env!("CARGO_PKG_VERSION"))).map(|v| UpdateInfo {
            version: v.to_string(),
            url: update::release_page(v),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens a release's page in the system browser. The address is built from the version, so
/// nothing but Luft's release pages on GitHub can be opened this way.
#[tauri::command]
pub fn update_open(app: AppHandle, version: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let version = Version::parse(&version).ok_or("not a version")?;
    app.opener().open_url(update::release_page(version), None::<&str>).map_err(|e| e.to_string())
}
