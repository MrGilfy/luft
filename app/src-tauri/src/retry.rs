//! Retry for mistakes: the user plays another move from the position before a mistake; it
//! is searched with the analysis' node count and classified with the same model and limits.
//! Accepted from Good upwards. Also the full better line for "Show better line".

use luft_core::{
    engine,
    game::{Side, TimeClass},
    review::{self, ExpectedPoints, FittedModel, MoveClass, Thresholds},
    uci::{Engine, Limit, Score},
};
use luft_store::Store;
use serde::Serialize;
use shakmaty::Position;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

#[derive(Clone, Debug, Serialize)]
pub struct RetryResult {
    pub class: MoveClass,
    pub ep_loss: f64,
    pub accepted: bool,
    /// Evaluation after the tried move, White's point of view.
    pub score_white: Score,
}

pub fn check(app: &AppHandle, game_id: i64, ply: u32, uci: &str) -> Result<RetryResult, String> {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let store = Store::open(&state.paths.database_file()).map_err(|e| e.to_string())?;
    let detail = store.game_detail(game_id).map_err(|e| e.to_string())?.ok_or("no such game")?;
    let stored = store.load_review(game_id).map_err(|e| e.to_string())?.ok_or("the game is not analysed")?;
    let index = ply.checked_sub(1).ok_or("no move")? as usize;
    let best = stored.lines.get(index).and_then(|l| l.first()).ok_or("no engine line for this position")?.clone();

    let g = &detail.game;
    let chess960 = g.variant == "chess960";
    let mut moves: Vec<String> = detail.moves.iter().take(index).map(|m| m.uci.clone()).collect();
    moves.push(uci.to_owned());
    let (pos, over) = review::play_line(detail.initial_fen.as_deref(), chess960, &moves).ok_or("illegal move")?;
    let mover = if index.is_multiple_of(2) { Side::White } else { Side::Black };
    let mover = if detail.initial_fen.as_deref().is_some_and(|f| f.split_whitespace().nth(1) == Some("b")) {
        if mover == Side::White { Side::Black } else { Side::White }
    } else {
        mover
    };
    let rating = match mover {
        Side::White => g.white.rating_before.or(g.white.rating_after),
        Side::Black => g.black.rating_before.or(g.black.rating_after),
    };
    let model = FittedModel::for_speed(g.time_class.as_deref().and_then(TimeClass::from_id));

    // The tried move's value for the mover.
    let after: Score = if over {
        if pos.is_checkmate() { Score::Mate(1) } else { Score::Cp(0) }
    } else {
        let mut e = start_engine(&settings, chess960)?;
        let err = |e: luft_core::engine::EngineError| e.to_string();
        e.position(detail.initial_fen.as_deref(), &moves).map_err(err)?;
        let result = e.search(Limit::Nodes(settings.analysis.depth.nodes()), |_| {}).map_err(err)?;
        // The engine speaks for the opponent, who is to move now.
        result.lines.first().map(|l| l.score.flip()).ok_or("the engine gave no line")?
    };
    let ep_before = model.ep(best.score, rating);
    let ep_after = model.ep(after, rating);
    let is_best = best.pv.first().is_some_and(|b| b == uci);
    let limits = settings.analysis.limits;
    let thresholds = Thresholds { excellent: limits.excellent, good: limits.good, inaccuracy: limits.inaccuracy, mistake: limits.mistake };
    let ep_loss = if is_best { 0.0 } else { (ep_before - ep_after).max(0.0) };
    let class = review::move_class(is_best, best.score, after, ep_loss, &thresholds);
    let white_to_move_after = pos.turn() == shakmaty::Color::White;
    // `after` is the mover's view; the mover is not to move now.
    let score_white = if white_to_move_after { after.flip() } else { after };
    Ok(RetryResult {
        class,
        ep_loss,
        accepted: matches!(class, MoveClass::Best | MoveClass::Excellent | MoveClass::Good),
        score_white,
    })
}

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
    let stored = store.load_review(game_id).map_err(|e| e.to_string())?.ok_or("the game is not analysed")?;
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
