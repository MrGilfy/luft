//! Puzzles from a game: the candidates of `luft_core::puzzle` searched again, deeper, one
//! move at a time, until the builder has its solution. Candidates run side by side on the pool;
//! each asks for its next search as soon as the last one arrives.

use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use luft_core::{
    puzzle::{self, Builder, Candidate, Puzzle, Rejected, Request},
    review::{Line, Review},
};
use shakmaty::Chess;

use crate::{AnalysisError, GameToAnalyse, Job, Pool};

/// Nodes per solver move of the verification search (default; adjustable in the settings).
pub const DEFAULT_NODES: u64 = 8_000_000;

/// A position to build a puzzle from: how the engine gets there, and the position itself.
#[derive(Clone, Debug)]
pub struct Start {
    /// `None`: standard start position.
    pub fen: Option<String>,
    /// Moves from `fen` to the position (its history, so repetitions count).
    pub history: Vec<String>,
    pub chess960: bool,
    pub position: Chess,
}

/// What became of one start.
#[derive(Clone, Debug)]
pub struct Built {
    pub result: Result<Puzzle, Rejected>,
    /// Searches it took and their time (wall clock, from its first search to its last).
    pub searches: u32,
    pub time: Duration,
    /// The best and next best line of the first solver move (deeper search).
    pub best: Option<Line>,
    pub second: Option<Line>,
}

/// One candidate of a game and what became of it.
#[derive(Clone, Debug)]
pub struct Found {
    pub candidate: Candidate,
    pub built: Built,
}

/// Searches the candidates of a reviewed game (`lines`: the stored lines per position) and
/// returns every candidate with its puzzle or the reason there is none. Without a known side of
/// the user there are none.
pub fn generate(
    pool: &Pool,
    game: &GameToAnalyse,
    review: &Review,
    lines: &[Vec<Line>],
    nodes: u64,
    cancelled: &dyn Fn() -> bool,
    done: &mut dyn FnMut(&Candidate, &Built),
) -> Result<Vec<Found>, AnalysisError> {
    let Some(user) = game.user else { return Ok(Vec::new()) };
    let mut candidates = puzzle::candidates(review, lines, user);
    let mut starts = Vec::new();
    let mut seen = std::collections::HashSet::new();
    candidates.retain(|c| {
        let history = game.moves[..c.index].to_vec();
        let Some((position, _)) = luft_core::review::play_line(game.initial_fen.as_deref(), game.chess960, &history) else { return false };
        // The same position again (a repetition): one puzzle.
        if !seen.insert(puzzle::position_key(&position)) {
            return false;
        }
        starts.push(Start { fen: game.initial_fen.clone(), history, chess960: game.chess960, position });
        true
    });
    let keys: Vec<(&str, String)> = candidates.iter().zip(&starts).map(|(c, s)| (c.phase.id(), puzzle::material_key(&s.position))).collect();
    let mut built = build(pool, starts, nodes, cancelled, &mut |i, b| done(&candidates[i], b))?;
    dedupe(&keys, &mut built);
    Ok(candidates.into_iter().zip(built).map(|(candidate, built)| Found { candidate, built }).collect())
}

/// One puzzle per phase and material in a game: the earlier one stays (candidates come in game
/// order), later ones become [`Rejected::Duplicate`].
fn dedupe(keys: &[(&str, String)], built: &mut [Built]) {
    let mut seen = std::collections::HashSet::new();
    for (key, b) in keys.iter().zip(built.iter_mut()) {
        if b.result.is_ok() && !seen.insert(key.clone()) {
            b.result = Err(Rejected::Duplicate);
        }
    }
}

/// Builds a puzzle from each start, searches side by side; `done` sees each one as soon as it
/// is finished (its index in `starts`).
pub fn build(pool: &Pool, starts: Vec<Start>, nodes: u64, cancelled: &dyn Fn() -> bool, done: &mut dyn FnMut(usize, &Built)) -> Result<Vec<Built>, AnalysisError> {
    let mut builders: Vec<Builder> = starts.iter().map(|s| Builder::new(s.position.clone())).collect();
    let mut searches = vec![0u32; starts.len()];
    let mut began = vec![Instant::now(); starts.len()];
    let mut times = vec![Duration::ZERO; starts.len()];
    let mut finished: Vec<Option<Built>> = vec![None; starts.len()];
    let finish = |b: &Builder, searches: u32, time: Duration| {
        let (best, second) = b.first_lines();
        let (best, second) = (best.cloned(), second.cloned());
        // The builder is cloned out to finish it while the others go on.
        Built { result: b.clone().finish(), searches, time, best, second }
    };
    let job = |tag: usize, b: &Builder, r: Request| {
        let s = &starts[tag];
        let mut moves = s.history.clone();
        moves.extend(b.moves().iter().cloned());
        let (nodes, multipv) = match r {
            Request::Solver => (nodes, 2),
            Request::Reply => (nodes / 2, 1),
        };
        Job { tag, fen: s.fen.clone(), moves, chess960: s.chess960, nodes, multipv }
    };
    let (tx, rx) = mpsc::channel();
    let mut first = Vec::new();
    for (tag, b) in builders.iter().enumerate() {
        if let Some(r) = b.request() {
            first.push(job(tag, b, r));
            searches[tag] += 1;
            began[tag] = Instant::now();
        } else {
            let built = finish(b, 0, Duration::ZERO);
            done(tag, &built);
            finished[tag] = Some(built);
        }
    }
    let mut running = first.len();
    pool.submit_to(first, &tx);
    while running > 0 {
        if cancelled() {
            pool.cancel();
            return Err(AnalysisError::Cancelled);
        }
        let (tag, result) = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(r) => r,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(AnalysisError::Engine("the engine pool stopped".into())),
        };
        let result = result.map_err(AnalysisError::Engine)?;
        running -= 1;
        let b = &mut builders[tag];
        b.feed(&result);
        match b.request() {
            Some(r) => {
                pool.submit_to(vec![job(tag, b, r)], &tx);
                searches[tag] += 1;
                running += 1;
            }
            None => {
                times[tag] = began[tag].elapsed();
                let built = finish(b, searches[tag], times[tag]);
                done(tag, &built);
                finished[tag] = Some(built);
            }
        }
    }
    Ok(finished.into_iter().map(|b| b.expect("every builder finished")).collect())
}
