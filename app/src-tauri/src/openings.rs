//! Openings: the library to learn from and the
//! lines you learn, with the drill and playing on against Stockfish after a line. Everything
//! comes from the bundled data; nothing here goes to the network. Stockfish plays only here, on
//! the Openings screen, and never while Play is open (rule 1).

use luft_core::{
    deviations::{self, Deviation},
    engine,
    explain::idea,
    library::{self, Card, Opening, SearchResult, Side},
    review::{self, ExpectedPoints, FittedModel, MoveClass, Thresholds},
    uci::{Engine, Limit, Score},
};
use luft_store::{LearnedAttempt, LearnedLine, NewLine};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{puzzles::open_store, state::AppState, sync::now_ms};

type CmdResult<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// The library's openings as cards.
#[tauri::command]
pub async fn library_cards() -> CmdResult<Vec<Card>> {
    blocking(|| Ok(library::library())).await
}

/// Openings and variations by name; your side's first.
#[tauri::command]
pub async fn library_search(query: String, side: Side) -> CmdResult<SearchResult> {
    blocking(move || Ok(library::search(&query, side))).await
}

/// One opening: a library id or `f:<family>`.
#[tauri::command]
pub async fn library_opening(id: String) -> CmdResult<Opening> {
    blocking(move || library::opening(&id).ok_or_else(|| format!("unknown opening {id}"))).await
}

/// An opening lesson: the line it teaches (the main line, with
/// your answer where it needs one), the side it is learned as, what each move does, and what
/// opponents often play instead. Only for
/// the library's openings; the sentences are made in the UI.
#[derive(Serialize)]
pub struct Lesson {
    pub side: &'static str,
    pub uci: Vec<String>,
    pub ideas: Vec<idea::MoveIdea>,
    pub deviations: Vec<Deviation>,
}

#[tauri::command]
pub async fn opening_lesson(id: String) -> CmdResult<Lesson> {
    blocking(move || {
        let o = library::opening(&id).filter(|o| o.in_library).ok_or_else(|| format!("no lesson for {id}"))?;
        let uci = library::lesson_line(&id).ok_or_else(|| format!("no lesson for {id}"))?;
        let ideas = idea::line_ideas(&uci)?;
        let side = if o.main.side == Side::White { "white" } else { "black" };
        Ok(Lesson { side, uci, ideas, deviations: deviations::of(&id) })
    })
    .await
}

/// A learned line for the Train list: with its opening's name, and whether it is that opening's
/// main line (a second line of the same opening is named by its variation).
#[derive(Serialize)]
pub struct LearnedView {
    #[serde(flatten)]
    pub line: LearnedLine,
    pub opening_name: String,
    pub main: bool,
}

fn view(line: LearnedLine) -> LearnedView {
    let (opening_name, main) = match library::name_and_main(&line.opening) {
        Some((name, main)) => (name, main == line.moves),
        // An id the bundled data no longer has: the line's own name.
        None => (line.name.clone(), false),
    };
    LearnedView { line, opening_name, main }
}

/// Your learned lines, the earliest due first.
#[tauri::command]
pub async fn learned_lines(app: AppHandle) -> CmdResult<Vec<LearnedView>> {
    blocking(move || Ok(open_store(&app)?.learned_lines().map_err(|e| e.to_string())?.into_iter().map(view).collect())).await
}

/// Learn this: puts a line on your list, due now.
#[tauri::command]
pub async fn learn_line(app: AppHandle, line: NewLine) -> CmdResult<LearnedView> {
    if !matches!(line.side.as_str(), "white" | "black") || line.moves.is_empty() {
        return Err("not a line to learn".into());
    }
    if !library::legal(&line.moves) {
        return Err("the line has an illegal move".into());
    }
    blocking(move || open_store(&app)?.add_learned_line(&line, now_ms()).map(view).map_err(|e| e.to_string())).await
}

/// Takes a line off your list.
#[tauri::command]
pub async fn unlearn_line(app: AppHandle, id: i64) -> CmdResult<()> {
    blocking(move || open_store(&app)?.remove_learned_line(id).map_err(|e| e.to_string())).await
}

/// Records a run of a line in the drill and moves it on in the repetition.
#[tauri::command]
pub async fn learned_finish(app: AppHandle, attempt: LearnedAttempt) -> CmdResult<LearnedView> {
    blocking(move || open_store(&app)?.record_learned_attempt(&attempt, now_ms()).map(view).map_err(|e| e.to_string())).await
}

/// One step of playing on against Stockfish after a line.
#[derive(Clone, Debug, Serialize)]
pub struct PlayOnStep {
    /// Your move's class, judged like a game's moves in the review (same model and limits);
    /// `None` when no move was given.
    pub class: Option<MoveClass>,
    /// Accepted from Good upwards.
    pub accepted: bool,
    /// Stockfish's move where yours was not accepted: the arrow.
    pub best: Option<String>,
    /// Stockfish's reply after an accepted move (or in the position given), when asked for.
    pub reply: Option<String>,
}

/// A reply is picked among Stockfish's top 3 that lose at most this much against its best, so
/// the lines vary.
const REPLY_SPREAD_CP: i32 = 30;

fn cp(score: Score) -> i32 {
    match score {
        Score::Cp(x) => x,
        Score::Mate(n) if n > 0 => 100_000 - n,
        Score::Mate(n) => -100_000 - n,
    }
}

/// Plays on from `moves` (UCI from the start). With `uci`, judges your move first; with `reply`,
/// Stockfish answers (after your move if it is accepted). `seed` picks among near-equal replies.
#[tauri::command]
pub async fn opening_play_on(app: AppHandle, moves: Vec<String>, uci: Option<String>, reply: bool, seed: u64) -> CmdResult<PlayOnStep> {
    blocking(move || play_on(&app, &moves, uci.as_deref(), reply, seed)).await
}

fn play_on(app: &AppHandle, moves: &[String], uci: Option<&str>, want_reply: bool, seed: u64) -> CmdResult<PlayOnStep> {
    let state = app.state::<AppState>();
    if state.analysis.play_visible() {
        return Err("Stockfish does not play while Play is open".into());
    }
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let mut all = moves.to_vec();
    if let Some(u) = uci {
        all.push(u.to_owned());
    }
    let (_, over) = review::play_line(None, false, &all).ok_or("not a legal line")?;
    let path = settings.engine.path.clone().or_else(engine::find).ok_or("no engine found")?;
    let err = |e: luft_core::engine::EngineError| e.to_string();
    let mut e = Engine::start(&path, false).map_err(|e| e.to_string())?;
    e.set_option("Threads", settings.engine.threads).map_err(err)?;
    e.set_option("Hash", settings.engine.hash_mb).map_err(err)?;
    e.set_option("MultiPV", 3).map_err(err)?;
    e.send("ucinewgame").map_err(err)?;
    e.sync().map_err(err)?;
    let nodes = Limit::Nodes(settings.analysis.depth.nodes());

    let mut step = PlayOnStep { class: None, accepted: true, best: None, reply: None };
    if let Some(u) = uci {
        e.position(None, moves).map_err(err)?;
        let before = e.search(nodes, |_| {}).map_err(err)?;
        let best = before.lines.first().ok_or("the engine gave no line")?.clone();
        let class = if best.pv.first().is_some_and(|b| b == u) {
            MoveClass::Best
        } else {
            // Your move's value: the engine speaks for the side to move after it.
            let after = if over {
                let (pos, _) = review::play_line(None, false, &all).ok_or("not a legal line")?;
                if shakmaty::Position::is_checkmate(&pos) { Score::Mate(1) } else { Score::Cp(0) }
            } else {
                e.position(None, &all).map_err(err)?;
                let r = e.search(nodes, |_| {}).map_err(err)?;
                r.lines.first().map(|l| l.score.flip()).ok_or("the engine gave no line")?
            };
            let model = FittedModel::for_speed(None);
            let loss = (model.ep(best.score, None) - model.ep(after, None)).max(0.0);
            let l = settings.analysis.limits;
            review::move_class(false, best.score, after, loss, &Thresholds { excellent: l.excellent, good: l.good, inaccuracy: l.inaccuracy, mistake: l.mistake })
        };
        step.class = Some(class);
        step.accepted = matches!(class, MoveClass::Best | MoveClass::Excellent | MoveClass::Good);
        if !step.accepted {
            step.best = best.pv.first().cloned();
            return Ok(step);
        }
    }
    if want_reply && !over {
        e.position(None, &all).map_err(err)?;
        let r = e.search(nodes, |_| {}).map_err(err)?;
        let top = r.lines.first().map(|l| cp(l.score)).ok_or("the engine gave no line")?;
        let near: Vec<&String> = r.lines.iter().filter(|l| top - cp(l.score) <= REPLY_SPREAD_CP).filter_map(|l| l.pv.first()).collect();
        step.reply = near.get((seed % near.len().max(1) as u64) as usize).map(|m| (*m).clone());
    }
    Ok(step)
}
