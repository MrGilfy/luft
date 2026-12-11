//! Importing PGN files (file dialog or drag and drop).
//!
//! Two steps: `inspect` counts the games and finds out whether the user's side is known
//! (linked usernames, remembered names); if not, the UI asks "Which player are you?" with the
//! most frequent names. `import` then parses, checks and stores the games.

use std::{
    collections::HashMap,
    fs::File,
    io::BufReader,
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use luft_core::{
    Platform, Settings,
    game::{PreparedGame, Source},
    pgn,
};
use luft_store::{ImportedVia, InsertStats, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{state::AppState, sync::now_ms};

const BATCH: usize = 200;
/// Problems listed in the result; the rest are only counted.
const MAX_PROBLEMS: usize = 100;
/// Names offered in "Which player are you?".
const MAX_NAMES: usize = 6;

static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Serialize)]
pub struct FileInfo {
    path: PathBuf,
    name: String,
    games: u32,
    /// The file could not be read or is not a PGN file.
    error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct NameCount {
    name: String,
    games: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Inspection {
    files: Vec<FileInfo>,
    games: u32,
    /// Games in which one of the user's known names plays.
    matched: u32,
    /// Most frequent player names in the games without a known name.
    names: Vec<NameCount>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    file: String,
    /// 1-based game number in the file (0: the file itself).
    game: usize,
    reason: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ImportReport {
    files: u32,
    added: u32,
    duplicate: u32,
    skipped: u32,
    problems: Vec<Problem>,
}

#[derive(Clone, Serialize)]
struct Progress {
    file: String,
    files_done: u32,
    files_total: u32,
    games: u32,
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn open_pgn(path: &Path) -> Result<BufReader<File>, String> {
    let is_pgn = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pgn"));
    if !is_pgn {
        return Err("not a PGN file".into());
    }
    if !path.is_file() {
        return Err("file not found".into());
    }
    File::open(path).map(BufReader::new).map_err(|e| e.to_string())
}

/// The user's names: linked usernames and remembered names.
fn known_names(settings: &Settings) -> Vec<String> {
    let mut names: Vec<String> = Platform::ALL.iter().filter_map(|p| settings.accounts.get(*p).map(str::to_owned)).collect();
    names.extend(settings.import.my_names.iter().cloned());
    names
}

fn is_known(names: &[String], player: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(player.trim()))
}

pub fn inspect(app: &AppHandle, paths: Vec<PathBuf>) -> Inspection {
    let state = app.state::<AppState>();
    let names = state.settings.lock().map(|s| known_names(&s)).unwrap_or_default();
    let mut files = Vec::new();
    let (mut games, mut matched) = (0u32, 0u32);
    let mut counts: HashMap<String, (String, u32)> = HashMap::new();
    for path in paths {
        let name = file_name(&path);
        let mut info = FileInfo { path: path.clone(), name, games: 0, error: None };
        match open_pgn(&path) {
            Ok(reader) => {
                let result = pgn::split_games(reader, |_, text| {
                    info.games += 1;
                    let white = pgn::header(&text, "White").unwrap_or("").trim();
                    let black = pgn::header(&text, "Black").unwrap_or("").trim();
                    if is_known(&names, white) || is_known(&names, black) {
                        matched += 1;
                    } else {
                        for player in [white, black] {
                            if !player.is_empty() && player != "?" {
                                counts.entry(player.to_lowercase()).or_insert_with(|| (player.to_owned(), 0)).1 += 1;
                            }
                        }
                    }
                    ControlFlow::Continue(())
                });
                if let Err(err) = result {
                    info.error = Some(err.to_string());
                }
            }
            Err(err) => info.error = Some(err),
        }
        games += info.games;
        files.push(info);
    }
    let mut names: Vec<NameCount> = counts.into_values().map(|(name, games)| NameCount { name, games }).collect();
    names.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.name.cmp(&b.name)));
    names.truncate(MAX_NAMES);
    Inspection { files, games, matched, names }
}

pub fn import(app: &AppHandle, paths: Vec<PathBuf>, my_name: Option<String>, remember: bool) -> Result<ImportReport, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("an import is already running".into());
    }
    let result = run_import(app, paths, my_name, remember);
    RUNNING.store(false, Ordering::SeqCst);
    app.state::<AppState>().analysis.wake();
    let _ = app.emit("games-changed", ());
    result
}

fn run_import(app: &AppHandle, paths: Vec<PathBuf>, my_name: Option<String>, remember: bool) -> Result<ImportReport, String> {
    let state = app.state::<AppState>();
    let my_name = my_name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
    if remember && let Some(name) = &my_name {
        let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
        if !is_known(&settings.import.my_names, name) {
            let mut next = settings.clone();
            next.import.my_names.push(name.clone());
            let next = next.sanitized();
            next.save(&state.paths.settings_file()).map_err(|e| e.to_string())?;
            *settings = next;
        }
    }
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let mut names = known_names(&settings);
    names.extend(my_name);

    let mut store = Store::open(&state.paths.database_file()).map_err(|e| e.to_string())?;
    let file_names: Vec<String> = paths.iter().map(|p| file_name(p)).collect();
    let import_id = store.create_import(&file_names, now_ms()).map_err(|e| e.to_string())?;
    let mut report = ImportReport { files: paths.len() as u32, ..ImportReport::default() };
    let mut stats = InsertStats::default();
    let problem = |report: &mut ImportReport, file: &str, game: usize, reason: String| {
        report.skipped += u32::from(game > 0);
        if report.problems.len() < MAX_PROBLEMS {
            report.problems.push(Problem { file: file.to_owned(), game, reason });
        }
    };
    let files_total = paths.len() as u32;
    let mut games_seen = 0u32;

    for (files_done, path) in paths.iter().enumerate() {
        let file = file_name(path);
        let reader = match open_pgn(path) {
            Ok(reader) => reader,
            Err(err) => {
                problem(&mut report, &file, 0, err);
                continue;
            }
        };
        let mut batch: Vec<PreparedGame> = Vec::new();
        let mut failure: Option<String> = None;
        let mut flush = |batch: &mut Vec<PreparedGame>, store: &mut Store| -> Result<(), String> {
            let s = store
                .insert_games(&std::mem::take(batch), ImportedVia::File, Some(import_id), now_ms(), None)
                .map_err(|e| e.to_string())?;
            stats.add(s);
            Ok(())
        };
        let read = pgn::split_games(reader, |index, text| {
            games_seen += 1;
            match prepare(text, &names, &settings) {
                Ok(game) => batch.push(game),
                Err(reason) => problem(&mut report, &file, index, reason),
            }
            if batch.len() >= BATCH {
                if let Err(err) = flush(&mut batch, &mut store) {
                    failure = Some(err);
                    return ControlFlow::Break(());
                }
                let _ = app.emit(
                    "import-progress",
                    Progress { file: file.clone(), files_done: files_done as u32, files_total, games: games_seen },
                );
            }
            ControlFlow::Continue(())
        });
        if let Some(err) = failure {
            return Err(err);
        }
        if let Err(err) = read {
            problem(&mut report, &file, 0, err.to_string());
        }
        flush(&mut batch, &mut store)?;
    }
    report.added = stats.added + stats.upgraded;
    report.duplicate = stats.duplicate;
    store.finish_import(import_id, stats, report.skipped).map_err(|e| e.to_string())?;
    if let Some(account) = settings.accounts.get(Platform::Chesscom) {
        store.derive_chesscom_ratings(account).map_err(|e| e.to_string())?;
    }
    Ok(report)
}

/// One game of a file: parsed, checked, side and linked account set.
fn prepare(text: String, names: &[String], settings: &Settings) -> Result<PreparedGame, String> {
    let parsed = pgn::parse(&text).map_err(|e| e.to_string())?;
    let mut game = pgn::game_from_file(text, &parsed).map_err(|e| e.to_string())?;
    game.user_color = pgn::side_of(&game, names);
    // A file game of a linked account counts for that account's rating pools.
    let platform = match game.source {
        Source::Chesscom => Some(Platform::Chesscom),
        Source::Lichess => Some(Platform::Lichess),
        Source::Pgn => None,
    };
    if let Some(account) = platform.and_then(|p| settings.accounts.get(p))
        && let Some(side) = pgn::side_of(&game, &[account.to_owned()])
    {
        game.account = Some(account.to_owned());
        game.user_color = Some(side);
    }
    pgn::prepare(game).map_err(|e| e.to_string())
}
