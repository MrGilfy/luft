//! The opening explorer's data: a file of a few MB built from a month of Lichess games
//! (`tools/explorer-build`, docs/opening-explorer-plan.md), published as the asset of a release
//! of its own (tag `explorer-data`) beside a manifest with its format, size and SHA-256.
//!
//! Downloaded only when you ask, resumable, paused while Play is open; checked against the
//! manifest's checksum before it replaces the old file. Luft never looks for newer data on its
//! own: only "Check for new data" in Settings asks. While Play is open the explorer answers
//! nothing (rule 1).

use std::{
    io::Read,
    ops::ControlFlow,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use luft_adapters::{Downloader, Fetched};
use luft_core::explorer::{self, Band, FORMAT, Header, Manifest, ReadError, Speed, Tree};
use serde::Serialize;
use sha2::{Digest, Sha256};
use shakmaty::{CastlingMode, Chess, fen::Fen, san::SanPlus};
use tauri::{AppHandle, Emitter, Manager};

use crate::{state::AppState, sync::now_ms};

type CmdResult<T> = Result<T, String>;

/// Where the data is published: a release of its own on the public repository, so the data can
/// be improved without a new version of Luft (owner, 2026-12-18).
const BASE_URL: &str = "https://github.com/MrGilfy/luft/releases/download/explorer-data/";
const MANIFEST: &str = "opening-explorer.json";

/// The base URL; `LUFT_EXPLORER_URL` points it elsewhere to try a download against a local
/// server (docs/releasing.md).
fn base_url() -> String {
    let base = std::env::var("LUFT_EXPLORER_URL").unwrap_or_else(|_| BASE_URL.into());
    if base.ends_with('/') { base } else { base + "/" }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Idle,
    /// Asking for the manifest.
    Checking,
    Downloading,
    /// Waiting while Play is open.
    Paused,
    /// Checking the file's checksum and reading it.
    Verifying,
    Failed,
}

/// The file on disk.
#[derive(Clone, Debug, Serialize)]
pub struct Installed {
    pub month: String,
    /// Games counted in the month.
    pub games: u64,
    pub bytes: u64,
    /// A test file says what it is.
    pub note: Option<String>,
    /// The file is for a newer Luft: it is kept but not used.
    pub newer: bool,
    /// The file cannot be read.
    pub damaged: Option<String>,
}

/// What the last check found.
#[derive(Clone, Debug, Serialize)]
pub struct Remote {
    pub month: String,
    pub size: u64,
    /// Newer data than installed (or none installed).
    pub newer_data: bool,
    /// The data needs a newer Luft.
    pub needs_update: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ExplorerStatus {
    pub phase: Phase,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub error: Option<String>,
    pub installed: Option<Installed>,
    /// Set by "Check for new data" (this session only; nothing is checked on its own).
    pub remote: Option<Remote>,
    pub checked_at: Option<i64>,
    /// A download stopped earlier (bytes on disk); "Download" continues it.
    pub partial: u64,
}

#[derive(Default)]
pub struct Explorer {
    status: Mutex<ExplorerStatus>,
    running: AtomicBool,
    stop: AtomicBool,
    /// The tree once read; `None` until the first lookup and after a change on disk.
    tree: Mutex<Option<Loaded>>,
}

#[derive(Clone)]
enum Loaded {
    Tree(Arc<Tree>),
    Missing,
    Newer,
    Damaged(String),
}

impl Explorer {
    fn update(&self, app: &AppHandle, f: impl FnOnce(&mut ExplorerStatus)) {
        let snapshot = match self.status.lock() {
            Ok(mut s) => {
                f(&mut s);
                s.clone()
            }
            Err(_) => return,
        };
        let _ = app.emit("explorer-status", snapshot);
    }

    fn forget_tree(&self) {
        if let Ok(mut t) = self.tree.lock() {
            *t = None;
        }
    }
}

/// Reads only the start of a compressed file: its format and header.
fn read_header(path: &Path) -> Result<Header, ReadError> {
    let file = std::fs::File::open(path).map_err(|_| ReadError::Damaged("cannot open"))?;
    let mut d = zstd::Decoder::new(file).map_err(|_| ReadError::Damaged("not zstd"))?;
    let mut start = [0u8; 14];
    d.read_exact(&mut start).map_err(|_| ReadError::Damaged("too short"))?;
    let format = explorer::format_of(&start)?;
    if format > FORMAT {
        return Err(ReadError::Newer(format));
    }
    let len = u32::from_le_bytes([start[10], start[11], start[12], start[13]]) as usize;
    let mut json = vec![0u8; len.min(1 << 20)];
    d.read_exact(&mut json).map_err(|_| ReadError::Damaged("header"))?;
    serde_json::from_slice(&json).map_err(|_| ReadError::Damaged("header"))
}

fn read_tree(path: &Path) -> Result<Tree, ReadError> {
    let bytes = std::fs::read(path).map_err(|_| ReadError::Damaged("cannot open"))?;
    let mut d = zstd::Decoder::new(bytes.as_slice()).map_err(|_| ReadError::Damaged("not zstd"))?;
    // The format first, so a newer file is turned down before it is unpacked.
    let mut start = [0u8; 10];
    d.read_exact(&mut start).map_err(|_| ReadError::Damaged("too short"))?;
    let format = explorer::format_of(&start)?;
    if format > FORMAT {
        return Err(ReadError::Newer(format));
    }
    let mut all = start.to_vec();
    d.read_to_end(&mut all).map_err(|_| ReadError::Damaged("cut off"))?;
    Tree::read(all)
}

fn installed(app: &AppHandle) -> Option<Installed> {
    let state = app.state::<AppState>();
    let path = state.paths.explorer_file();
    let bytes = std::fs::metadata(&path).ok()?.len();
    let manifest: Option<Manifest> = std::fs::read(state.paths.explorer_manifest()).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let empty = |newer, damaged| Installed {
        month: manifest.as_ref().map(|m| m.month.clone()).unwrap_or_default(),
        games: manifest.as_ref().map_or(0, |m| m.games),
        bytes,
        note: None,
        newer,
        damaged,
    };
    Some(match read_header(&path) {
        Ok(h) => Installed {
            games: h.games[explorer::BANDS - 1] + h.games[explorer::SLICES - 1],
            month: h.month,
            bytes,
            note: h.note,
            newer: false,
            damaged: None,
        },
        Err(ReadError::Newer(_)) => empty(true, None),
        Err(e) => empty(false, Some(e.to_string())),
    })
}

fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let part = std::fs::metadata(state.paths.explorer_download()).map(|m| m.len()).unwrap_or(0);
    let installed = installed(app);
    state.explorer.update(app, |s| {
        s.partial = part;
        s.installed = installed;
    });
}

#[tauri::command]
pub fn explorer_status(app: AppHandle) -> ExplorerStatus {
    let state = app.state::<AppState>();
    if !state.explorer.running.load(Ordering::SeqCst) {
        refresh(&app);
    }
    state.explorer.status.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Fetches the manifest (a few hundred bytes).
fn fetch_manifest(app: &AppHandle) -> Result<Manifest, String> {
    let state = app.state::<AppState>();
    let part = state.paths.data_dir().join("opening-explorer.json.check");
    Downloader::discard(&part);
    let fetched = Downloader::new().fetch(&(base_url() + MANIFEST), &part, &mut |_, _| ControlFlow::Continue(()));
    let bytes = std::fs::read(&part);
    Downloader::discard(&part);
    fetched.map_err(manifest_error)?;
    serde_json::from_slice(&bytes.map_err(|e| e.to_string())?).map_err(|e| format!("the description of the data cannot be read ({e})"))
}

/// A missing manifest in words: the release `explorer-data` is not there (before the data's first
/// publication, or the repository cannot be reached under its name).
fn manifest_error(e: String) -> String {
    if e == "the server answered 404" { "there is no explorer data to download yet; try again later".into() } else { e }
}

fn installed_sha(app: &AppHandle) -> Option<String> {
    let bytes = std::fs::read(app.state::<AppState>().paths.explorer_manifest()).ok()?;
    serde_json::from_slice::<Manifest>(&bytes).ok().map(|m| m.sha256)
}

/// "Check for new data": asks for the manifest once. Never downloads.
#[tauri::command]
pub fn explorer_check(app: AppHandle) {
    let state = app.state::<AppState>();
    if state.analysis.play_visible() || state.explorer.running.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let state = app.state::<AppState>();
        state.explorer.update(&app, |s| {
            s.phase = Phase::Checking;
            s.error = None;
        });
        let result = fetch_manifest(&app);
        let have = installed_sha(&app);
        state.explorer.update(&app, |s| {
            s.phase = Phase::Idle;
            match result {
                Ok(m) => {
                    s.checked_at = Some(now_ms());
                    s.remote = Some(Remote { newer_data: have.as_deref() != Some(m.sha256.as_str()), needs_update: m.format > FORMAT, month: m.month, size: m.size });
                }
                Err(e) => s.error = Some(e),
            }
        });
        state.explorer.running.store(false, Ordering::SeqCst);
        refresh(&app);
    });
}

/// Downloads (or continues downloading) the data, checks it and puts it in place.
#[tauri::command]
pub fn explorer_download(app: AppHandle) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if state.explorer.running.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    state.explorer.stop.store(false, Ordering::SeqCst);
    thread::spawn(move || {
        let result = run(&app);
        let state = app.state::<AppState>();
        state.explorer.update(&app, |s| match result {
            Ok(()) => {
                s.phase = Phase::Idle;
                s.error = None;
            }
            Err(e) => {
                eprintln!("[explorer] failed: {e}");
                s.phase = Phase::Failed;
                s.error = Some(e);
            }
        });
        state.explorer.running.store(false, Ordering::SeqCst);
        refresh(&app);
    });
    Ok(())
}

#[tauri::command]
pub fn explorer_stop(app: AppHandle) {
    app.state::<AppState>().explorer.stop.store(true, Ordering::SeqCst);
}

/// Removes the data and any partial download.
#[tauri::command]
pub fn explorer_remove(app: AppHandle) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if state.explorer.running.load(Ordering::SeqCst) {
        return Err("the explorer data is being downloaded".into());
    }
    for p in [state.paths.explorer_file(), state.paths.explorer_manifest()] {
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    Downloader::discard(&state.paths.explorer_download());
    state.explorer.forget_tree();
    state.explorer.update(&app, |s| *s = ExplorerStatus::default());
    refresh(&app);
    Ok(())
}

fn sha256(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

fn run(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let ex = &state.explorer;
    let paths = &state.paths;
    let part = paths.explorer_download();
    let stopped = || ex.stop.load(Ordering::SeqCst);
    let play = || state.analysis.play_visible();
    std::fs::create_dir_all(paths.data_dir()).map_err(|e| e.to_string())?;
    ex.update(app, |s| {
        s.phase = Phase::Checking;
        s.error = None;
    });
    let manifest = fetch_manifest(app)?;
    if manifest.format > FORMAT {
        return Err("the new explorer data needs a newer version of Luft".into());
    }

    let url = base_url() + &manifest.file;
    let downloader = Downloader::new();
    loop {
        if stopped() {
            return Ok(());
        }
        if play() {
            ex.update(app, |s| s.phase = Phase::Paused);
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        ex.update(app, |s| s.phase = Phase::Downloading);
        let fetched = downloader.fetch(&url, &part, &mut |done, total| {
            ex.update(app, |s| {
                s.downloaded = done;
                s.total = total.or(Some(manifest.size));
            });
            if stopped() || play() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        })?;
        if let Fetched::Complete(_) = fetched {
            break;
        }
    }

    ex.update(app, |s| s.phase = Phase::Verifying);
    let size = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if size != manifest.size || sha256(&part)? != manifest.sha256 {
        Downloader::discard(&part);
        return Err("the downloaded file does not match its checksum; try again".into());
    }
    read_tree(&part).map_err(|e| {
        Downloader::discard(&part);
        e.to_string()
    })?;
    std::fs::rename(&part, paths.explorer_file()).map_err(|e| e.to_string())?;
    Downloader::discard(&part);
    let json = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(paths.explorer_manifest(), json).map_err(|e| e.to_string())?;
    ex.forget_tree();
    ex.update(app, |s| {
        if let Some(r) = &mut s.remote {
            r.newer_data = false;
        }
    });
    eprintln!("[explorer] installed the data of {} ({} bytes)", manifest.month, manifest.size);
    Ok(())
}

fn tree(app: &AppHandle) -> Loaded {
    let state = app.state::<AppState>();
    let Ok(mut t) = state.explorer.tree.lock() else { return Loaded::Damaged("busy".into()) };
    if let Some(loaded) = &*t {
        return loaded.clone();
    }
    let path = state.paths.explorer_file();
    let loaded = if !path.exists() {
        Loaded::Missing
    } else {
        match read_tree(&path) {
            Ok(tree) => Loaded::Tree(Arc::new(tree)),
            Err(ReadError::Newer(_)) => Loaded::Newer,
            Err(e) => Loaded::Damaged(e.to_string()),
        }
    };
    *t = Some(loaded.clone());
    loaded
}

/// A move from the position, most played first.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub uci: String,
    pub san: String,
    pub white: u64,
    pub draws: u64,
    pub black: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Answer {
    /// Not downloaded.
    Missing,
    /// The file is for a newer Luft.
    Newer,
    Damaged { error: String },
    /// Play is open: nothing is looked up.
    Paused,
    /// Too few games from here, also at all ratings.
    Few { month: String },
    Moves {
        month: String,
        /// Games from the position in the slice shown.
        total: u64,
        /// Your band had too few games: all ratings are shown.
        fallback: bool,
        moves: Vec<Row>,
        note: Option<String>,
    },
}

/// The moves played from `fen` at `band` and `speed`; all ratings where the band has too few.
#[tauri::command]
pub async fn explorer_lookup(app: AppHandle, fen: String, speed: Speed, band: Band) -> CmdResult<Answer> {
    if app.state::<AppState>().analysis.play_visible() {
        return Ok(Answer::Paused);
    }
    let tree = match tree(&app) {
        Loaded::Tree(t) => t,
        Loaded::Missing => return Ok(Answer::Missing),
        Loaded::Newer => return Ok(Answer::Newer),
        Loaded::Damaged(error) => return Ok(Answer::Damaged { error }),
    };
    let fen: Fen = fen.parse().map_err(|e| format!("{e}"))?;
    let pos: Chess = fen.into_position(CastlingMode::Standard).map_err(|e| format!("{e}"))?;
    let month = tree.header().month.clone();
    let note = tree.header().note.clone();
    let (found, fallback) = match tree.moves(&pos, explorer::slice(speed, Some(band))) {
        Some(found) => (found, false),
        None => match tree.moves(&pos, explorer::slice(speed, None)) {
            Some(found) => (found, true),
            None => return Ok(Answer::Few { month }),
        },
    };
    let (total, moves) = found;
    let moves = moves
        .into_iter()
        .map(|(m, s)| Row {
            uci: m.to_uci(CastlingMode::Standard).to_string(),
            san: SanPlus::from_move(pos.clone(), m).to_string(),
            white: s.white,
            draws: s.draws,
            black: s.black,
        })
        .collect();
    Ok(Answer::Moves { month, total, fallback, moves, note })
}

#[cfg(test)]
mod tests {
    use super::*;
    use luft_core::explorer::{Counter, SLICES, write};
    use shakmaty::Position;

    /// Before the release `explorer-data` exists, GitHub answers 404: said in words, no crash.
    #[test]
    fn a_missing_release_is_said_in_words() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/{MANIFEST}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let _ = write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
            }
        });
        let part = std::env::temp_dir().join(format!("luft-explorer-404-{}.part", std::process::id()));
        let fetched = Downloader::new().fetch(&url, &part, &mut |_, _| ControlFlow::Continue(()));
        Downloader::discard(&part);
        assert_eq!(fetched.map_err(manifest_error).unwrap_err(), "there is no explorer data to download yet; try again later");
        assert_eq!(manifest_error("timed out".into()), "timed out");
    }

    fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("luft-explorer-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, zstd::bulk::compress(bytes, 3).unwrap()).unwrap();
        path
    }

    fn tree_bytes() -> Vec<u8> {
        let mut c = Counter::new(100);
        let pos = Chess::default();
        let m = pos.legal_moves()[0];
        c.add(Speed::Rapid, Band::From1400, 0, &[(explorer::key(&pos), explorer::move_code(&m))]);
        let header = Header { month: "2026-11".into(), min_games: 1, min_move_games: 1, min_move_permille: 0, plies: 30, games: vec![0; SLICES], note: Some("test".into()) };
        write(&header, &c.finish(1, 1, 0))
    }

    #[test]
    fn reads_a_compressed_tree_and_its_header() {
        let path = file("ok.bin.zst", &tree_bytes());
        assert_eq!(read_header(&path).unwrap().note.as_deref(), Some("test"));
        let tree = read_tree(&path).unwrap();
        assert_eq!(tree.positions(), 2, "the start in its band and in all ratings");
    }

    #[test]
    fn turns_down_a_newer_format_and_a_damaged_file() {
        let mut newer = tree_bytes();
        newer[8..10].copy_from_slice(&(FORMAT + 1).to_le_bytes());
        let path = file("newer.bin.zst", &newer);
        assert_eq!(read_header(&path).err(), Some(ReadError::Newer(FORMAT + 1)));
        assert_eq!(read_tree(&path).err(), Some(ReadError::Newer(FORMAT + 1)));
        let bytes = tree_bytes();
        let path = file("cut.bin.zst", &bytes[..bytes.len() - 2]);
        assert!(matches!(read_tree(&path), Err(ReadError::Damaged(_))));
        let path = file("other.bin.zst", b"something else entirely");
        assert_eq!(read_tree(&path).err(), Some(ReadError::NotExplorer));
    }
}
