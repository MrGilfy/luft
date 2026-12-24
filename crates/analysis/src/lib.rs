//! Engine analysis of a game: searches every position with the pool, following the cache
//! rules, verifies the candidates of special classes with a deeper search, and reviews the game
//! (`luft_core::review`).
//!
//! Cache rules: a position is looked up in or written to
//! the shared cache only if it did not occur earlier in the same game; its key is the FEN
//! without the fullmove number (the 50-move counter is part of it). Every other position is
//! searched with the complete move sequence, so draws by repetition are seen.

pub mod pool;
pub mod puzzles;

use std::collections::{BTreeSet, HashSet};

use luft_core::{
    game::{Side, TimeClass},
    review::{self, ExpectedPoints, FittedModel, GameInput, Line, MoveClass, Review, Special, Thresholds},
};
use luft_store::{StoredLines, Store};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position, fen::Fen, uci::UciMove};

pub use pool::{Job, Pool};

/// Search settings of the background analysis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub nodes: u64,
    pub multipv: u32,
    /// Nodes of the verification search, as a multiple of `nodes`; 0 skips it (development
    /// tools only: the app always verifies).
    pub verify_factor: u64,
    pub thresholds: Thresholds,
    pub special: Special,
    /// Steepness of the expected-points model (1.0 = as fitted).
    pub steepness: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            nodes: 1_000_000,
            multipv: 3,
            verify_factor: 4,
            thresholds: Thresholds::default(),
            special: Special::default(),
            steepness: luft_core::review::ep_model::DEFAULT_STEEPNESS,
        }
    }
}

/// The game as the analysis needs it.
#[derive(Clone, Debug)]
pub struct GameToAnalyse {
    pub initial_fen: Option<String>,
    pub chess960: bool,
    pub moves: Vec<String>,
    pub ratings: [Option<i32>; 2],
    pub user: Option<Side>,
    pub time_class: Option<TimeClass>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AnalysisError {
    #[error("cancelled")]
    Cancelled,
    #[error("engine: {0}")]
    Engine(String),
    #[error("game: {0}")]
    Game(String),
    #[error("database: {0}")]
    Store(String),
}

/// Position of a game: everything needed to search it either way.
struct Ply {
    /// FEN with all fields (searched on its own) and the cache key (without fullmove number).
    fen: String,
    key: String,
    /// The position as repetitions count it: board, side to move, castling, en passant
    /// (no counters).
    identity: String,
    terminal: bool,
}

fn replay(game: &GameToAnalyse) -> Result<Vec<Ply>, AnalysisError> {
    let mode = if game.chess960 { CastlingMode::Chess960 } else { CastlingMode::Standard };
    let mut pos: Chess = match &game.initial_fen {
        None => Chess::default(),
        Some(fen) => {
            let fen: Fen = fen.parse().map_err(|e| AnalysisError::Game(format!("{e}")))?;
            match fen.clone().into_position(mode) {
                Ok(p) => p,
                Err(_) => fen.into_position(CastlingMode::Chess960).map_err(|e| AnalysisError::Game(format!("{e}")))?,
            }
        }
    };
    let describe = |pos: &Chess| {
        let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
        let key = fen.rsplit_once(' ').map(|(k, _)| k.to_owned()).unwrap_or_else(|| fen.clone());
        let identity = key.rsplit_once(' ').map(|(k, _)| k.to_owned()).unwrap_or_else(|| key.clone());
        let terminal = pos.legal_moves().is_empty();
        Ply { fen, key, identity, terminal }
    };
    let mut plies = vec![describe(&pos)];
    for (i, uci) in game.moves.iter().enumerate() {
        let m = uci
            .parse::<UciMove>()
            .ok()
            .and_then(|u| u.to_move(&pos).ok())
            .ok_or_else(|| AnalysisError::Game(format!("illegal move {uci} at half-move {}", i + 1)))?;
        pos.play_unchecked(m);
        plies.push(describe(&pos));
    }
    Ok(plies)
}

/// One step of progress: positions known so far and their total, and the position whose lines
/// just arrived (index 0 = start position; from the cache or a search), if any.
#[derive(Clone, Copy, Debug)]
pub struct Step<'a> {
    pub done: usize,
    pub total: usize,
    pub position: Option<(usize, &'a [Line])>,
}

/// Called for every step, so the UI can show progress and draw the evaluation as it fills in.
pub type Progress<'a> = &'a mut dyn FnMut(Step<'_>);

/// Searches and reviews one game. `config` is the stored engine configuration (cache key);
/// `cancelled` is checked while waiting for results.
pub fn analyse(
    pool: &Pool,
    store: &mut Store,
    config: i64,
    game: &GameToAnalyse,
    settings: &Settings,
    progress: Progress<'_>,
    cancelled: &dyn Fn() -> bool,
) -> Result<(Vec<StoredLines>, Review), AnalysisError> {
    let plies = replay(game)?;
    let mut lines: Vec<StoredLines> = plies.iter().map(|_| StoredLines { lines: Vec::new(), from_cache: false }).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut jobs = Vec::new();
    let mut cacheable: Vec<usize> = Vec::new();
    for (i, ply) in plies.iter().enumerate() {
        let first = seen.insert(ply.identity.as_str());
        if ply.terminal {
            continue;
        }
        if first {
            if let Some(hit) = store.cached_lines(config, &ply.key).map_err(|e| AnalysisError::Store(e.to_string()))? {
                lines[i] = StoredLines { lines: hit, from_cache: true };
                continue;
            }
            cacheable.push(i);
            jobs.push(Job { tag: i, fen: Some(ply.fen.clone()), moves: Vec::new(), chess960: game.chess960, nodes: settings.nodes, multipv: settings.multipv });
        } else {
            // Seen before in this game: search with the full history (repetitions).
            jobs.push(history_job(game, i, settings.nodes, settings.multipv));
        }
    }
    let total = plies.iter().filter(|p| !p.terminal).count();
    let mut done = total - jobs.len();
    progress(Step { done, total, position: None });
    for (i, l) in lines.iter().enumerate() {
        if l.from_cache {
            progress(Step { done, total, position: Some((i, &l.lines)) });
        }
    }
    // Each result goes into the cache as it arrives, so a cancelled analysis keeps its work.
    let mut cache_error: Option<String> = None;
    for (tag, result) in run(pool, jobs, cancelled, &mut |tag, result| {
        done += 1;
        progress(Step { done, total, position: Some((tag, result)) });
        if cacheable.contains(&tag)
            && let Err(e) = store.cache_lines(config, &plies[tag].key, result)
        {
            cache_error.get_or_insert(e.to_string());
        }
    })? {
        lines[tag].lines = result;
    }
    if let Some(e) = cache_error {
        return Err(AnalysisError::Store(e));
    }

    let model = FittedModel::for_speed(game.time_class).with_steepness(settings.steepness);
    let mut review = review_game(game, &lines, &model, settings)?;

    // Verification: candidates of special classes are searched again, deeper; so is the position
    // after a move whose two searches contradict each other, since that search decides.
    let special = review
        .moves
        .iter()
        .filter(|m| m.is_only_move || matches!(m.class, MoveClass::Great | MoveClass::Brilliant | MoveClass::Miss))
        .map(|m| m.ply as usize - 1);
    let contradicted = review.moves.iter().filter(|m| m.contradicted).map(|m| m.ply as usize).filter(|&i| !plies[i].terminal);
    let candidates: BTreeSet<usize> = special.chain(contradicted).collect();
    if settings.verify_factor > 0 && !candidates.is_empty() {
        let jobs = candidates
            .iter()
            .map(|&i| history_job(game, i, settings.nodes * settings.verify_factor, settings.multipv.max(2)))
            .collect();
        for (tag, result) in run(pool, jobs, cancelled, &mut |_, _| {})? {
            if !result.is_empty() {
                lines[tag] = StoredLines { lines: result, from_cache: false };
            }
        }
        review = review_game(game, &lines, &model, settings)?;
    }
    Ok((lines, review))
}

fn history_job(game: &GameToAnalyse, ply: usize, nodes: u64, multipv: u32) -> Job {
    Job {
        tag: ply,
        fen: game.initial_fen.clone(),
        moves: game.moves[..ply].to_vec(),
        chess960: game.chess960,
        nodes,
        multipv,
    }
}

/// Runs the jobs on the pool; `arrived` sees every result as soon as it comes in.
fn run(
    pool: &Pool,
    jobs: Vec<Job>,
    cancelled: &dyn Fn() -> bool,
    arrived: &mut dyn FnMut(usize, &[Line]),
) -> Result<Vec<(usize, Vec<Line>)>, AnalysisError> {
    let count = jobs.len();
    let rx = pool.submit(jobs);
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        if cancelled() {
            pool.cancel();
            return Err(AnalysisError::Cancelled);
        }
        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok((tag, Ok(result))) => {
                arrived(tag, &result);
                out.push((tag, result));
            }
            Ok((_, Err(err))) => {
                pool.cancel();
                return Err(AnalysisError::Engine(err));
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(AnalysisError::Cancelled),
        }
    }
    Ok(out)
}

fn review_game(
    game: &GameToAnalyse,
    lines: &[StoredLines],
    model: &dyn ExpectedPoints,
    settings: &Settings,
) -> Result<Review, AnalysisError> {
    let only: Vec<Vec<Line>> = lines.iter().map(|l| l.lines.clone()).collect();
    let input = GameInput {
        initial_fen: game.initial_fen.as_deref(),
        chess960: game.chess960,
        moves: &game.moves,
        lines: &only,
        ratings: game.ratings,
        user: game.user,
    };
    review::review(&input, model, &settings.thresholds, &settings.special).map_err(|e| AnalysisError::Game(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use luft_core::engine;
    use luft_store::EngineConfig;

    /// Runs only where Stockfish is installed: a short game, analysed twice (the second time
    /// from the cache), with a repeated position searched with its history.
    #[test]
    fn analyses_a_game_with_a_real_engine() {
        let Some(path) = engine::find() else { return };
        let pool = Pool::start(path, 2, 16).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let config = store
            .engine_config_id(&EngineConfig {
                engine_name: pool.engine_name.clone(),
                engine_version: pool.engine_name.clone(),
                nodes: 20_000,
                multipv: 3,
                hash_mb: 16,
            })
            .unwrap();
        // 1. Nf3 Nf6 2. Ng1 Ng8: the start position occurs again.
        let game = GameToAnalyse {
            initial_fen: None,
            chess960: false,
            moves: ["g1f3", "g8f6", "f3g1", "f6g8", "e2e4"].iter().map(|s| s.to_string()).collect(),
            ratings: [Some(1500), Some(1500)],
            user: Some(Side::White),
            time_class: Some(TimeClass::Blitz),
        };
        let settings = Settings { nodes: 20_000, ..Settings::default() };
        let mut steps = Vec::new();
        let (lines, review) = analyse(&pool, &mut store, config, &game, &settings, &mut |s| steps.push((s.done, s.total, s.position.map(|p| p.0))), &|| false).unwrap();
        assert_eq!(lines.len(), 6);
        assert!(lines.iter().all(|l| !l.lines.is_empty()));
        assert_eq!(lines[0].lines.len(), 3, "MultiPV 3");
        assert!(!lines[4].from_cache, "the repeated start position");
        assert_eq!(steps.last().map(|s| (s.0, s.1)), Some((6, 6)));
        let mut reported: Vec<usize> = steps.iter().filter_map(|s| s.2).collect();
        reported.sort_unstable();
        assert_eq!(reported, (0..6).collect::<Vec<_>>(), "every position is reported once");
        assert_eq!(review.moves.len(), 5);
        assert!(review.players[0].accuracy.is_some());

        // Again: positions without history come from the cache, the repetition is searched.
        let (lines, _) = analyse(&pool, &mut store, config, &game, &settings, &mut |_| {}, &|| false).unwrap();
        assert!(lines[0].from_cache && lines[1].from_cache);
        assert!(!lines[4].from_cache);
    }

    #[test]
    fn pool_pauses_and_cancels() {
        let Some(path) = engine::find() else { return };
        let pool = Pool::start(path, 1, 16).unwrap();
        let job = |tag| Job { tag, fen: None, moves: Vec::new(), chess960: false, nodes: 20_000, multipv: 1 };
        pool.pause(true);
        let rx = pool.submit(vec![job(1)]);
        assert!(rx.recv_timeout(std::time::Duration::from_millis(400)).is_err(), "nothing runs while paused");
        pool.pause(false);
        let (tag, result) = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert_eq!(tag, 1);
        assert!(!result.unwrap().is_empty());

        pool.pause(true);
        let rx = pool.submit(vec![job(2), job(3)]);
        pool.cancel();
        pool.pause(false);
        assert!(rx.recv_timeout(std::time::Duration::from_millis(600)).is_err(), "canceled jobs never report");
    }
}
