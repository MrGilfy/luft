//! The Lichess puzzle database: downloaded only when you ask, resumable,
//! paused while Play is open (a live game keeps its bandwidth and CPU), imported into its own
//! catalogue file, and checked for a newer file at most every 30 days, never downloaded
//! without your confirmation.

use std::{
    fs::File,
    io::{BufReader, Read},
    ops::ControlFlow,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use luft_adapters::{Downloader, Fetched, RemoteFile};
use luft_core::puzzle::lichess::DATABASE_URL;
use luft_store::{Catalogue, SourceFile};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{state::AppState, sync::now_ms};

type CmdResult<T> = Result<T, String>;

/// How often the app asks whether a newer file is offered.
const CHECK_EVERY_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Idle,
    /// Asking the server for the file's date and size.
    Checking,
    Downloading,
    /// Waiting while Play is open.
    Paused,
    Importing,
    Failed,
}

/// The catalogue on disk.
#[derive(Clone, Debug, Serialize)]
pub struct Installed {
    pub puzzles: u64,
    /// The file's date on the server (HTTP date).
    pub file_date: Option<String>,
    pub imported_at: Option<i64>,
    /// Size of the catalogue file.
    pub bytes: u64,
}

/// A newer file on the server.
#[derive(Clone, Debug, Serialize)]
pub struct Update {
    pub file_date: Option<String>,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DbStatus {
    pub phase: Phase,
    /// Download progress (bytes).
    pub downloaded: u64,
    pub total: Option<u64>,
    /// Import progress: compressed bytes read, puzzles read and kept.
    pub import_read: u64,
    pub rows: u64,
    pub kept: u64,
    pub error: Option<String>,
    pub installed: Option<Installed>,
    pub update: Option<Update>,
    pub checked_at: Option<i64>,
    /// A download stopped earlier (bytes on disk); "Download" continues it.
    pub partial: u64,
}

#[derive(Default)]
pub struct LichessDb {
    status: Mutex<DbStatus>,
    running: AtomicBool,
    stop: AtomicBool,
}

impl LichessDb {
    fn update(&self, app: &AppHandle, f: impl FnOnce(&mut DbStatus)) {
        let snapshot = match self.status.lock() {
            Ok(mut s) => {
                f(&mut s);
                s.clone()
            }
            Err(_) => return,
        };
        let _ = app.emit("lichess-db-status", snapshot);
    }
}

/// Reads what is on disk into the status (catalogue, update check, partial download).
fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let path = state.paths.lichess_puzzles_file();
    let part = std::fs::metadata(state.paths.lichess_puzzles_download()).map(|m| m.len()).unwrap_or(0);
    let info = Catalogue::open(&path).ok().flatten().and_then(|c| c.info().ok());
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    state.lichess_db.update(app, |s| {
        s.partial = part;
        s.checked_at = info.as_ref().and_then(|i| i.checked_at);
        s.update = info.as_ref().filter(|i| i.update_available()).and_then(|i| i.remote.as_ref()).map(|r| Update { file_date: r.last_modified.clone(), size: r.size });
        s.installed = info.map(|i| Installed { puzzles: i.puzzles, file_date: i.source.last_modified, imported_at: i.imported_at, bytes });
    });
}

#[tauri::command]
pub fn lichess_db_status(app: AppHandle) -> DbStatus {
    let state = app.state::<AppState>();
    if !state.lichess_db.running.load(Ordering::SeqCst) {
        refresh(&app);
    }
    state.lichess_db.status.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Downloads (or continues downloading) the file and imports it. Also used for an update.
#[tauri::command]
pub fn lichess_db_download(app: AppHandle) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if state.lichess_db.running.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    state.lichess_db.stop.store(false, Ordering::SeqCst);
    thread::spawn(move || {
        let result = run(&app);
        let state = app.state::<AppState>();
        state.lichess_db.update(&app, |s| match result {
            Ok(_) => {
                s.phase = Phase::Idle;
                s.error = None;
            }
            Err(e) => {
                eprintln!("[lichess-db] failed: {e}");
                s.phase = Phase::Failed;
                s.error = Some(e);
            }
        });
        state.lichess_db.running.store(false, Ordering::SeqCst);
        refresh(&app);
    });
    Ok(())
}

/// Stops a download or import; a download continues where it stopped next time.
#[tauri::command]
pub fn lichess_db_stop(app: AppHandle) {
    app.state::<AppState>().lichess_db.stop.store(true, Ordering::SeqCst);
}

/// Removes the catalogue and any partial download. Puzzles you were already shown stay.
#[tauri::command]
pub fn lichess_db_remove(app: AppHandle) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if state.lichess_db.running.load(Ordering::SeqCst) {
        return Err("the puzzle database is being downloaded or imported".into());
    }
    Catalogue::remove(&state.paths.lichess_puzzles_file()).map_err(|e| e.to_string())?;
    Downloader::discard(&state.paths.lichess_puzzles_download());
    state.lichess_db.update(&app, |s| *s = DbStatus::default());
    refresh(&app);
    Ok(())
}

/// Asks whether a newer file is offered: with `force` now, else only when the catalogue is
/// installed and the last check is 30 days old. Never downloads.
#[tauri::command]
pub fn lichess_db_check(app: AppHandle, force: bool) {
    let state = app.state::<AppState>();
    let path = state.paths.lichess_puzzles_file();
    let Some(info) = Catalogue::open(&path).ok().flatten().and_then(|c| c.info().ok()) else { return };
    let due = info.checked_at.is_none_or(|at| now_ms() - at >= CHECK_EVERY_MS);
    if !(force || due) || state.analysis.play_visible() || state.lichess_db.running.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let state = app.state::<AppState>();
        state.lichess_db.update(&app, |s| s.phase = Phase::Checking);
        let result = Downloader::new().head(DATABASE_URL).and_then(|remote| {
            let c = Catalogue::open(&path).map_err(|e| e.to_string())?.ok_or("the catalogue was removed")?;
            c.record_check(now_ms(), &source(&remote)).map_err(|e| e.to_string())
        });
        state.lichess_db.update(&app, |s| {
            s.phase = Phase::Idle;
            s.error = result.err();
        });
        state.lichess_db.running.store(false, Ordering::SeqCst);
        refresh(&app);
    });
}

fn source(r: &RemoteFile) -> SourceFile {
    SourceFile { etag: r.etag.clone(), last_modified: r.last_modified.clone(), size: r.size }
}

/// Counts the bytes read from the compressed file, for the import's progress.
struct Counting<R> {
    inner: R,
    read: Arc<AtomicU64>,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

fn run(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let db = &state.lichess_db;
    let paths = &state.paths;
    let part = paths.lichess_puzzles_download();
    let stopped = || db.stop.load(Ordering::SeqCst);
    let play = || state.analysis.play_visible();
    std::fs::create_dir_all(paths.data_dir()).map_err(|e| e.to_string())?;
    db.update(app, |s| {
        *s = DbStatus { installed: s.installed.clone(), partial: s.partial, ..DbStatus::default() };
        s.phase = Phase::Downloading;
    });

    // Download: stops (and later continues with Range) while Play is open.
    let downloader = Downloader::new();
    let remote = loop {
        if stopped() {
            return Ok(());
        }
        if play() {
            db.update(app, |s| s.phase = Phase::Paused);
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        db.update(app, |s| s.phase = Phase::Downloading);
        eprintln!("[lichess-db] downloading");
        let mut last = 0u64;
        let fetched = downloader.fetch(DATABASE_URL, &part, &mut |done, total| {
            if done - last >= 1 << 20 || Some(done) == total {
                last = done;
                db.update(app, |s| {
                    s.downloaded = done;
                    s.total = total;
                });
            }
            if stopped() || play() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        })?;
        if let Fetched::Complete(remote) = fetched {
            break remote;
        }
    };

    // Import into a new file; the old catalogue stays usable until the new one is complete.
    eprintln!("[lichess-db] importing");
    db.update(app, |s| s.phase = Phase::Importing);
    let read = Arc::new(AtomicU64::new(0));
    let file = BufReader::with_capacity(1 << 20, File::open(&part).map_err(|e| e.to_string())?);
    let csv = zstd::Decoder::new(Counting { inner: file, read: read.clone() }).map_err(|e| e.to_string())?;
    let built = paths.lichess_puzzles_building();
    let started = now_ms();
    let stats = Catalogue::build(&built, csv, &source(&remote), now_ms(), &mut |stats| {
        // CPU work: it waits while Play is open, like the analysis.
        while play() && !stopped() {
            db.update(app, |s| s.phase = Phase::Paused);
            thread::sleep(Duration::from_secs(1));
        }
        let read = read.load(Ordering::Relaxed);
        db.update(app, |s| {
            s.phase = Phase::Importing;
            s.import_read = read;
            s.rows = stats.read;
            s.kept = stats.kept;
        });
        if stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    })
    .map_err(|e| e.to_string())?;
    let Some(stats) = stats else { return Ok(()) };
    Catalogue::install(&built, &paths.lichess_puzzles_file()).map_err(|e| e.to_string())?;
    Downloader::discard(&part);
    eprintln!(
        "[lichess-db] imported {} of {} puzzles ({} not usable) in {} s",
        stats.kept,
        stats.read,
        stats.invalid,
        (now_ms() - started) / 1000
    );
    Ok(())
}
