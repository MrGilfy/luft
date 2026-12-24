//! Insights screen: one report over the user's games for the filters in effect, and
//! "Analyze the rest" and "Update all". Database work runs off the main thread.

use std::{collections::HashMap, sync::Mutex};

use luft_core::insights::{self, GameFacts, Report, Scan};
use luft_store::{GameFilter, InsightOptions, OutdatedGames, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{state::AppState, sync::now_ms};

type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
pub struct InsightsPayload {
    pub report: Report,
    /// What the filters can offer (independent of the filters in effect).
    pub options: InsightOptions,
    /// Games with an earlier rating only, left out of the accuracy ("Update all").
    pub outdated: OutdatedGames,
    /// Half-moves of the games never analyzed, and the measured time per
    /// half-move of a first analysis: the "Analyze the rest" estimate.
    pub rest_plies: u64,
    /// The background analysis takes all of those without being asked (again).
    pub rest_waiting: bool,
    pub ms_per_ply: Option<f64>,
}

/// What Insights reads from each analysis (mistakes with motifs and positions, phase accuracy
/// over open positions), per analysis id, kept while the app runs: explaining a game takes a
/// while, and a finished analysis never changes (a new one gets a new id).
#[derive(Default)]
pub struct MistakeCache(Mutex<HashMap<i64, Scan>>);

/// Fills in each analyzed game's scan, scanning the games not seen before. Returns how many
/// were scanned.
fn add_mistakes(store: &Store, cache: &MistakeCache, games: &mut [GameFacts]) -> luft_store::Result<usize> {
    let mut map = cache.0.lock().unwrap_or_else(|e| e.into_inner());
    let mut scanned = 0;
    for g in games.iter_mut() {
        let Some(analysis) = g.analysis_id else { continue };
        if let Some(found) = map.get(&analysis) {
            g.scan = found.clone();
            continue;
        }
        let (Some(detail), Some(stored)) = (store.game_detail(g.id)?, store.load_review(g.id)?) else { continue };
        let Some(review) = stored.review.as_ref().filter(|_| stored.analysis_id == analysis) else { continue };
        let moves: Vec<String> = detail.moves.iter().map(|m| m.uci.clone()).collect();
        let found = insights::scan(detail.initial_fen.as_deref(), detail.game.variant == "chess960", &moves, review, &stored.lines, g.color);
        scanned += 1;
        g.scan = found.clone();
        map.insert(analysis, found);
    }
    Ok(scanned)
}

fn open_store(app: &AppHandle) -> CmdResult<Store> {
    let state = app.state::<AppState>();
    Store::open(&state.paths.database_file()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn insights_report(app: AppHandle, filter: GameFilter) -> CmdResult<InsightsPayload> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&app)?;
        let started = std::time::Instant::now();
        let mut games = store.insight_games(&filter).map_err(|e| e.to_string())?;
        let scanned = add_mistakes(&store, &app.state::<AppState>().mistakes, &mut games).map_err(|e| e.to_string())?;
        let report = insights::report(&games, now_ms());
        let options = store.insight_options().map_err(|e| e.to_string())?;
        let (rest_plies, rest_waiting) = store.unanalyzed(&filter).map_err(|e| e.to_string())?;
        let ms_per_ply = store.ms_per_ply().map_err(|e| e.to_string())?;
        let outdated = store.outdated_games(&filter).map_err(|e| e.to_string())?;
        eprintln!("[insights] {} games ({scanned} newly scanned for motifs) in {} ms", games.len(), started.elapsed().as_millis());
        Ok(InsightsPayload { report, options, outdated, rest_plies, rest_waiting, ms_per_ply })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Analyze the rest": the filter's games never analyzed go to the background
/// analysis (whatever "Analyze automatically" says), which resumes if it was paused or stopped.
/// Returns how many games were added.
#[tauri::command]
pub async fn insights_analyze(app: AppHandle, filter: GameFilter) -> CmdResult<u32> {
    to_background(app, move |store| store.request_analysis(&filter)).await
}

/// "Update all": the filter's games with an earlier rating only are rated again in the
/// background, whatever the setting; the request is stored and outlives a restart. Returns how
/// many games were added.
#[tauri::command]
pub async fn insights_update(app: AppHandle, filter: GameFilter) -> CmdResult<u32> {
    to_background(app, move |store| store.request_update(&filter)).await
}

async fn to_background(app: AppHandle, ask: impl FnOnce(&mut Store) -> luft_store::Result<u32> + Send + 'static) -> CmdResult<u32> {
    let added = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || ask(&mut open_store(&app)?).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    if added > 0 {
        app.state::<AppState>().analysis.hold(false);
        let _ = app.emit("games-changed", ());
    }
    Ok(added)
}
