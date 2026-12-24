//! Playing on from a mistake in the review of a finished game: the better move is on the board and
//! you play on against Stockfish. The engine side: your move judged, Stockfish's answer, the
//! evaluation where the exercise starts and ends. What the goal is and whether it is reached is
//! decided in the UI (`lib/playOn.svelte.ts`).
//!
//! No engine beside a game in progress (docs/fair-play.md, rule 1): nothing starts while Play is
//! open, and a running search stops when Play is shown.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use luft_core::{
    engine,
    game::{Side, TimeClass},
    play_on::{self, Judged, Over, Place},
    review::{self, ExpectedPoints, FittedModel, Line, Thresholds},
    uci::{Engine, Limit, Score},
};
use luft_store::Store;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

/// As many lines as the analysis of a game searches.
const LINES: u32 = 3;
/// A reply is picked among Stockfish's lines that lose at most this much against its best, so a
/// second try differs.
const REPLY_SPREAD_CP: i32 = 30;

/// The engine of the exercise and the positions it has searched.
struct Session {
    path: PathBuf,
    threads: u32,
    hash_mb: u32,
    engine: Engine,
    /// Lines by position: the game's moves up to there and the moves played on.
    seen: HashMap<(i64, Vec<String>), Vec<Line>>,
}

#[derive(Default)]
pub struct PlayOn {
    session: Mutex<Option<Session>>,
    /// Counts the stops: a search begun before the last one is given up.
    stops: AtomicU64,
}

impl PlayOn {
    /// Gives up a running search. The engine process ends with `quit`.
    pub fn stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }

    fn quit(&self) {
        self.stop();
        if let Ok(mut s) = self.session.lock() {
            *s = None;
        }
    }
}

/// One step of the exercise.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Step {
    /// Your move, when one was given.
    pub judged: Option<Judged>,
    /// The better move where yours was taken back.
    pub best: Option<String>,
    /// The evaluation where the other side moves now, from your view, and your expected points.
    pub score: Option<Score>,
    pub ep: Option<f64>,
    /// Stockfish's move.
    pub reply: Option<String>,
    /// The game is over after your move or the reply.
    pub over: Option<Over>,
}

/// The game a step belongs to.
struct Start {
    id: i64,
    initial_fen: Option<String>,
    chess960: bool,
    /// The moves up to where you move, the exercise's included.
    moves: Vec<String>,
    rating: Option<i32>,
    model: FittedModel,
}

fn cp(score: Score) -> i32 {
    match score {
        Score::Cp(x) => x,
        Score::Mate(n) if n > 0 => 100_000 - n,
        Score::Mate(n) => -100_000 - n,
    }
}

fn start(app: &AppHandle, id: i64, ply: u32, moves: &[String]) -> CmdResult<Start> {
    let state = app.state::<AppState>();
    let store = Store::open(&state.paths.database_file()).map_err(|e| e.to_string())?;
    let detail = store.game_detail(id).map_err(|e| e.to_string())?.ok_or("no such game")?;
    let stored = store.load_review(id).map_err(|e| e.to_string())?.and_then(|r| r.review).ok_or("the game is not analyzed")?;
    let index = ply.checked_sub(1).ok_or("no move")? as usize;
    let mistake = stored.moves.get(index).ok_or("no such move")?;
    if !matches!(mistake.class, review::MoveClass::Mistake | review::MoveClass::Miss | review::MoveClass::Blunder) || detail.game.user_color.as_deref() != Some(mistake.color.id()) {
        return Err("not a mistake of yours".into());
    }
    let player = if mistake.color == Side::White { &detail.game.white } else { &detail.game.black };
    let mut all: Vec<String> = detail.moves.iter().take(index).map(|m| m.uci.clone()).collect();
    all.extend(moves.iter().cloned());
    Ok(Start {
        id,
        chess960: detail.game.variant == "chess960",
        rating: player.rating_before,
        model: FittedModel::for_speed(detail.game.time_class.as_deref().and_then(TimeClass::from_id)),
        initial_fen: detail.initial_fen,
        moves: all,
    })
}

/// Stockfish's lines for a position, searched like a game's positions in the review.
fn lines(app: &AppHandle, session: &mut Option<Session>, at: &Start, moves: &[String], stops: u64) -> CmdResult<Vec<Line>> {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let path = settings.engine.path.clone().or_else(engine::find).ok_or("no engine found")?;
    let err = |e: engine::EngineError| e.to_string();
    let (threads, hash_mb) = (settings.engine.threads, settings.engine.hash_mb);
    if !session.as_ref().is_some_and(|s| s.path == path && s.threads == threads && s.hash_mb == hash_mb) {
        let mut e = Engine::start(&path, false).map_err(err)?;
        e.set_option("Threads", threads).map_err(err)?;
        e.set_option("Hash", hash_mb).map_err(err)?;
        e.set_option("MultiPV", LINES).map_err(err)?;
        e.set_option("UCI_Chess960", at.chess960).map_err(err)?;
        e.send("ucinewgame").map_err(err)?;
        e.sync().map_err(err)?;
        *session = Some(Session { path, threads, hash_mb, engine: e, seen: HashMap::new() });
    }
    let s = session.as_mut().ok_or("no engine")?;
    let key = (at.id, moves.to_vec());
    if let Some(known) = s.seen.get(&key) {
        return Ok(known.clone());
    }
    s.engine.position(at.initial_fen.as_deref(), moves).map_err(err)?;
    let go_on = || !state.analysis.play_visible() && state.play_on.stops.load(Ordering::SeqCst) == stops;
    let result = s.engine.search_while(Limit::Nodes(settings.analysis.depth.nodes()), go_on).map_err(err)?.ok_or("stopped")?;
    let found: Vec<Line> = result.lines.iter().map(|i| Line { score: i.score, pv: i.pv.clone(), depth: i.depth }).collect();
    if found.is_empty() {
        return Err("the engine gave no line".into());
    }
    s.seen.insert(key, found.clone());
    Ok(found)
}

/// Runs `f` with the engine, which goes when something fails (the next step starts a new one).
fn with_engine<T>(app: &AppHandle, f: impl FnOnce(&mut Option<Session>, u64) -> CmdResult<T>) -> CmdResult<T> {
    let state = app.state::<AppState>();
    let stops = state.play_on.stops.load(Ordering::SeqCst);
    let mut session = state.play_on.session.lock().map_err(|e| e.to_string())?;
    if state.analysis.play_visible() {
        *session = None;
        return Err("Stockfish does not play while Play is open".into());
    }
    if state.play_on.stops.load(Ordering::SeqCst) != stops {
        return Err("stopped".into());
    }
    let out = f(&mut session, stops);
    if out.is_err() {
        *session = None;
    }
    out
}

fn step(app: &AppHandle, id: i64, ply: u32, moves: &[String], uci: Option<&str>, seed: u64) -> CmdResult<Step> {
    let at = start(app, id, ply, moves)?;
    let settings = app.state::<AppState>().settings.lock().map_err(|e| e.to_string())?.clone();
    with_engine(app, |session, stops| {
        let mut out = Step::default();
        let mut all = at.moves.clone();
        all.extend(uci.map(str::to_owned));
        let ended = |moves: &[String], mover: bool| play_on::over(at.initial_fen.as_deref(), at.chess960, moves, mover);
        out.over = ended(&all, true)?;
        // A draw ends it whatever the move was worth: there is nothing to take back in a finished game.
        if let Some(Over { points, draw: Some(_) }) = out.over {
            out.ep = Some(points);
            return Ok(out);
        }
        // The other side's lines judge your move and hold its answer.
        let after = if out.over.is_some() { Vec::new() } else { lines(app, session, &at, &all, stops)? };
        if let Some(uci) = uci {
            let before = lines(app, session, &at, &at.moves, stops)?;
            let l = settings.analysis.limits;
            let limits = Thresholds { excellent: l.excellent, good: l.good, inaccuracy: l.inaccuracy, mistake: l.mistake };
            let place = Place { initial_fen: at.initial_fen.as_deref(), chess960: at.chess960, moves: &at.moves, rating: at.rating };
            let judged = play_on::judge(&place, uci, &before, &after, &at.model, &limits)?;
            let back = judged.taken_back;
            out.judged = Some(judged);
            if back {
                out.best = before.first().and_then(|l| l.pv.first()).cloned();
                out.over = None;
                return Ok(out);
            }
        }
        if let Some(best) = after.first() {
            let score = best.score.flip();
            out.score = Some(score);
            out.ep = Some(at.model.ep(score, at.rating));
            let near: Vec<&String> = after.iter().filter(|l| cp(best.score) - cp(l.score) <= REPLY_SPREAD_CP).filter_map(|l| l.pv.first()).collect();
            out.reply = near.get((seed % near.len().max(1) as u64) as usize).map(|m| (*m).clone());
            if let Some(reply) = &out.reply {
                all.push(reply.clone());
                out.over = ended(&all, false)?;
            }
        } else {
            out.ep = out.over.map(|o| o.points);
        }
        Ok(out)
    })
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// A step from your mistake at `ply` of game `id`. `moves`: played instead so far, the better move
/// first. With `uci`: your next move, judged, then Stockfish's answer unless it is taken back;
/// without: Stockfish's answer to the last of `moves`. `seed` picks among near-equal answers.
#[tauri::command]
pub async fn review_play_on(app: AppHandle, id: i64, ply: u32, moves: Vec<String>, uci: Option<String>, seed: u64) -> CmdResult<Step> {
    blocking(move || step(&app, id, ply, &moves, uci.as_deref(), seed)).await
}

/// Stockfish's best move where you are to move: searched while you think, so that your move is
/// judged at once; the UI shows the piece on "Hint" only.
#[tauri::command]
pub async fn review_play_on_look(app: AppHandle, id: i64, ply: u32, moves: Vec<String>) -> CmdResult<Option<String>> {
    blocking(move || {
        let at = start(&app, id, ply, &moves)?;
        with_engine(&app, |session, stops| Ok(lines(&app, session, &at, &at.moves, stops)?.first().and_then(|l| l.pv.first()).cloned()))
    })
    .await
}

/// Ends the exercise: a running search stops, the engine goes.
#[tauri::command]
pub async fn review_play_on_stop(app: AppHandle) -> CmdResult<()> {
    blocking(move || {
        app.state::<AppState>().play_on.quit();
        Ok(())
    })
    .await
}
