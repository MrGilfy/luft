//! The full better line for "Show best move" in the review: the stored engine line, searched on
//! where it is short. (Retry, finding a better move yourself, left the review.)

use luft_core::{
    engine,
    review,
    uci::{Engine, Limit},
};
use luft_store::Store;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

fn start_engine(settings: &luft_core::settings::Settings, chess960: bool) -> Result<Engine, String> {
    let path = settings.engine.path.clone().or_else(engine::find).ok_or("no engine found")?;
    let mut e = Engine::start(&path, false).map_err(|e| e.to_string())?;
    let err = |e: luft_core::engine::EngineError| e.to_string();
    e.set_option("Threads", settings.engine.threads).map_err(err)?;
    e.set_option("Hash", settings.engine.hash_mb).map_err(err)?;
    e.set_option("UCI_Chess960", chess960).map_err(err)?;
    e.send("ucinewgame").map_err(err)?;
    e.sync().map_err(err)?;
    Ok(e)
}

/// Plies the better line should reach; stored lines that end earlier are searched on.
pub const BETTER_LINE_PLIES: usize = 8;

/// The engine's best line from the position before the move at `ply` (UCI). The stored line is
/// used as it is when it is long enough; otherwise its end position is searched (with the
/// analysis' node count) and the continuation appended, until it reaches `BETTER_LINE_PLIES`
/// or the game would be over.
pub fn better_line(app: &AppHandle, game_id: i64, ply: u32) -> Result<Vec<String>, String> {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let store = Store::open(&state.paths.database_file()).map_err(|e| e.to_string())?;
    let detail = store.game_detail(game_id).map_err(|e| e.to_string())?.ok_or("no such game")?;
    let stored = store.load_review(game_id).map_err(|e| e.to_string())?.ok_or("the game is not analyzed")?;
    let index = ply.checked_sub(1).ok_or("no move")? as usize;
    let mut line = stored.lines.get(index).and_then(|l| l.first()).ok_or("no engine line for this position")?.pv.clone();
    if line.len() >= BETTER_LINE_PLIES {
        line.truncate(BETTER_LINE_PLIES);
        return Ok(line);
    }
    let chess960 = detail.game.variant == "chess960";
    let history: Vec<String> = detail.moves.iter().take(index).map(|m| m.uci.clone()).collect();
    let mut engine: Option<Engine> = None;
    for _ in 0..3 {
        let mut moves = history.clone();
        moves.extend(line.iter().cloned());
        let Some((_, over)) = review::play_line(detail.initial_fen.as_deref(), chess960, &moves) else { break };
        if over || line.len() >= BETTER_LINE_PLIES {
            break;
        }
        if engine.is_none() {
            engine = Some(start_engine(&settings, chess960)?);
        }
        let e = engine.as_mut().ok_or("no engine")?;
        let err = |e: luft_core::engine::EngineError| e.to_string();
        e.position(detail.initial_fen.as_deref(), &moves).map_err(err)?;
        let result = e.search(Limit::Nodes(settings.analysis.depth.nodes()), |_| {}).map_err(err)?;
        let more = result.lines.first().map(|l| l.pv.clone()).unwrap_or_default();
        if more.is_empty() {
            break;
        }
        line.extend(more);
    }
    line.truncate(BETTER_LINE_PLIES);
    Ok(line)
}
