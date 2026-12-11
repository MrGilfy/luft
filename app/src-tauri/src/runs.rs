//! Puzzle runs: "Against the clock" and "Three lives", and the record of theme sets. Puzzles come straight from the
//! Lichess catalogue along the fixed ramp (`luft_core::puzzle::runs`) and are not copied into
//! your set: runs are unrated and stay out of the repetition. A run is stored when it ends.
//! Moves are checked on the screen as on Lichess (the solution's move, or any mate), without
//! the engine, so nothing waits.

use std::collections::HashSet;

use luft_core::puzzle::{
    Kind, lichess,
    runs::{self, RAMP_BAND, RunMode},
};
use luft_store::{Catalogue, Pick, RunRecord, RunSummary};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{
    puzzles::{PuzzleItem, open_store},
    state::AppState,
};

type CmdResult<T> = Result<T, String>;

/// Puzzles fetched at a time; the screen asks for more before they run out.
const BATCH: u32 = 8;
/// Past runs shown before a run.
const RECENT: u32 = 8;

/// What a mode needs before its first puzzle.
#[derive(Clone, Debug, Serialize)]
pub struct RunStart {
    /// The clock in seconds; `None` for Three lives.
    pub seconds: Option<u32>,
    pub lives: u32,
    pub best: Option<u32>,
    pub recent: Vec<RunSummary>,
    /// Whether the Lichess puzzles are downloaded (runs need them).
    pub ready: bool,
}

fn mode_of(id: &str) -> CmdResult<RunMode> {
    RunMode::parse(id).ok_or_else(|| format!("unknown run mode {id}"))
}

fn catalogue(app: &AppHandle) -> CmdResult<Option<Catalogue>> {
    let state = app.state::<AppState>();
    Catalogue::open(&state.paths.lichess_puzzles_file()).map_err(|e| e.to_string())
}

/// The rules, your best and your last runs of a mode.
#[tauri::command]
pub async fn puzzle_run_info(app: AppHandle, mode: String) -> CmdResult<RunStart> {
    let mode = mode_of(&mode)?;
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&app)?;
        let ready = catalogue(&app)?.is_some();
        Ok(RunStart {
            seconds: mode.seconds(),
            lives: runs::LIVES,
            best: store.best_run(mode.id(), None).map_err(|e| e.to_string())?,
            recent: store.recent_runs(mode.id(), None, RECENT).map_err(|e| e.to_string())?,
            ready,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The run's puzzles number `from` to `from + BATCH - 1`, each near its place on the ramp.
/// `exclude`: the catalogue ids this run already has. Puzzles from earlier runs and Lichess
/// puzzles in your set are skipped while others fit.
#[tauri::command]
pub async fn puzzle_run_puzzles(app: AppHandle, mode: String, from: u32, exclude: Vec<String>) -> CmdResult<Vec<PuzzleItem>> {
    let mode = mode_of(&mode)?;
    tauri::async_runtime::spawn_blocking(move || {
        let catalogue = catalogue(&app)?.ok_or("the Lichess puzzles are not downloaded")?;
        let store = open_store(&app)?;
        let mut seen: HashSet<String> = store.run_seen().map_err(|e| e.to_string())?;
        seen.extend(store.lichess_seen().map_err(|e| e.to_string())?);
        seen.extend(exclude);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
        let mut out = Vec::new();
        for n in from..from.saturating_add(BATCH) {
            let pick = Pick { target: runs::target(mode, n), first_band: Some(RAMP_BAND), ..Pick::default() };
            let seed = nanos.wrapping_mul(u64::from(n) + 1);
            // Everything seen: take one from an earlier run rather than none.
            let found = match catalogue.pick(&pick, &|id| seen.contains(id), seed).map_err(|e| e.to_string())? {
                Some(p) => Some(p),
                None => catalogue.pick(&pick, &|_| false, seed).map_err(|e| e.to_string())?,
            };
            let Some(p) = found else { break };
            seen.insert(p.id.clone());
            out.push(item_of(p));
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A catalogue puzzle as the screen shows it, without a place in your set (id 0).
fn item_of(p: lichess::Catalogued) -> PuzzleItem {
    let kind = match lichess::kind_of(&p.themes) {
        Kind::Win => "win",
        Kind::Hold => "hold",
    };
    PuzzleItem {
        id: 0,
        source: "lichess".into(),
        fen: p.fen,
        solution: p.solution,
        kind: kind.into(),
        phase: lichess::phase_of(&p.themes).map(str::to_owned),
        themes: p.themes,
        score: None,
        reason: None,
        last_move: Some(p.last_move),
        game: None,
        attempts: 0,
        solved: 0,
        last_result: None,
        step: 0,
        due_at: None,
        retired: false,
        rating: Some(p.rating),
        source_url: Some(format!("https://lichess.org/{}", p.game)),
        external_id: Some(p.id),
    }
}

/// A theme set's size, your best and your last sets of that theme.
#[derive(Clone, Debug, Serialize)]
pub struct SetInfo {
    pub size: u32,
    pub best: Option<u32>,
    pub recent: Vec<RunSummary>,
}

#[tauri::command]
pub async fn puzzle_set_info(app: AppHandle, theme: String) -> CmdResult<SetInfo> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&app)?;
        Ok(SetInfo {
            size: runs::SET_SIZE,
            best: store.best_run("theme", Some(&theme)).map_err(|e| e.to_string())?,
            recent: store.recent_runs("theme", Some(&theme), RECENT).map_err(|e| e.to_string())?,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Stores a finished theme set: puzzles of your set, already rated one by one as attempts.
#[tauri::command]
pub async fn puzzle_set_finish(app: AppHandle, run: RunRecord) -> CmdResult<RunSaved> {
    let Some(theme) = run.theme.clone().filter(|t| !t.is_empty()) else { return Err("a theme set needs its theme".into()) };
    if run.mode != "theme" || run.items.len() > runs::SET_SIZE as usize || run.items.iter().any(|i| i.puzzle_id.is_none()) {
        return Err("not a theme set".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut store = open_store(&app)?;
        let best_before = store.best_run("theme", Some(&theme)).map_err(|e| e.to_string())?;
        let id = store.save_run(&run).map_err(|e| e.to_string())?;
        Ok(RunSaved { id, best_before, best: best_before.unwrap_or(0).max(run.score) })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What a finished run changed: your best before it and now.
#[derive(Clone, Debug, Serialize)]
pub struct RunSaved {
    pub id: i64,
    pub best_before: Option<u32>,
    pub best: u32,
}

/// Stores a finished run.
#[tauri::command]
pub async fn puzzle_run_finish(app: AppHandle, run: RunRecord) -> CmdResult<RunSaved> {
    let mode = mode_of(&run.mode)?;
    if run.theme.is_some() || run.items.iter().any(|i| i.lichess_id.is_none() || i.puzzle_id.is_some()) {
        return Err("a run holds catalogue puzzles only".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut store = open_store(&app)?;
        let best_before = store.best_run(mode.id(), None).map_err(|e| e.to_string())?;
        let id = store.save_run(&run).map_err(|e| e.to_string())?;
        Ok(RunSaved { id, best_before, best: best_before.unwrap_or(0).max(run.score) })
    })
    .await
    .map_err(|e| e.to_string())?
}
