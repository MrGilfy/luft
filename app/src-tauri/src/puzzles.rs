//! Puzzles screen: the stored puzzles with their games, the check of a move
//! that differs from the solution, and the attempts.

use luft_adapters::Lichess;
use std::collections::BTreeMap;

use luft_core::{
    engine,
    explain::explain_game,
    game::Side,
    puzzle::{
        self, Kind,
        rating::{self, DIFFICULTY_OFFSET, Rating},
        weak,
    },
    uci::{Engine, Score},
};
use luft_store::{Catalogue, Pick, PuzzleRow, RatingState, Store, StoredPuzzle};
use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Position, fen::Fen, uci::UciMove};
use tauri::{AppHandle, Manager};

use crate::{state::AppState, sync::now_ms};

type CmdResult<T> = Result<T, String>;

/// One puzzle as the screen shows it.
#[derive(Clone, Debug, Serialize)]
pub struct PuzzleItem {
    pub id: i64,
    /// `game` (later also `lichess`).
    pub source: String,
    pub fen: String,
    /// UCI: solver, reply, …, solver.
    pub solution: Vec<String>,
    /// `win` or `hold`.
    pub kind: String,
    pub themes: Vec<String>,
    pub phase: Option<String>,
    /// The first move's score, solver's view.
    pub score: Option<Score>,
    /// Why the first move works (a fact of the move explanations), if proven.
    pub reason: Option<serde_json::Value>,
    /// The opponent's move that led to the position (UCI), shown as the last move.
    pub last_move: Option<String>,
    pub game: Option<PuzzleGame>,
    pub attempts: u32,
    pub solved: u32,
    pub last_result: Option<String>,
    /// Repetition step (0 = never tried) and when it is due again (ms).
    pub step: u8,
    pub due_at: Option<i64>,
    /// Not repeated: a Lichess puzzle once tried (shown once).
    pub retired: bool,
    /// Lichess: the puzzle's rating and its game on lichess.org.
    pub rating: Option<i32>,
    pub source_url: Option<String>,
    /// Lichess: the puzzle's id in the catalogue.
    pub external_id: Option<String>,
}

/// The game a puzzle comes from.
#[derive(Clone, Debug, Serialize)]
pub struct PuzzleGame {
    pub id: i64,
    pub opponent: String,
    pub vs_computer: bool,
    pub played_at: i64,
    pub date_precision: String,
    /// The user's move in the game: half-moves from the game's start position, counting it.
    pub ply: u32,
    /// The move the user played there (SAN).
    pub played: String,
}

pub(crate) fn open_store(app: &AppHandle) -> CmdResult<Store> {
    let state = app.state::<AppState>();
    Store::open(&state.paths.database_file()).map_err(|e| e.to_string())
}

fn item(store: &Store, row: luft_store::PuzzleRow) -> PuzzleItem {
    let p = row.puzzle;
    let game = p.game_id.and_then(|id| store.game_detail(id).ok().flatten());
    let index = p.position_index.unwrap_or(0);
    let (last_move, game) = match game {
        Some(d) => {
            let g = &d.game;
            let opponent = match g.user_color.as_deref() {
                Some("white") => g.black.name.clone(),
                Some("black") => g.white.name.clone(),
                _ => format!("{} – {}", g.white.name, g.black.name),
            };
            let last = index.checked_sub(1).and_then(|i| d.moves.get(i)).map(|m| m.uci.clone());
            let played = d.moves.get(index).map(|m| m.san.clone()).unwrap_or_default();
            let ply = index as u32 + 1;
            let game = PuzzleGame { id: g.id, opponent, vs_computer: g.vs_computer, played_at: g.played_at, date_precision: g.date_precision.clone(), ply, played };
            (last, Some(game))
        }
        None => (p.last_move.clone(), None),
    };
    let score = match (p.score_cp, p.score_mate) {
        (_, Some(m)) => Some(Score::Mate(m)),
        (Some(cp), _) => Some(Score::Cp(cp)),
        _ => None,
    };
    PuzzleItem {
        id: p.id,
        source: p.source,
        fen: p.fen,
        solution: p.solution,
        kind: p.kind,
        themes: p.themes,
        phase: p.phase,
        score,
        reason: p.reason.and_then(|r| serde_json::from_str(&r).ok()),
        last_move,
        game,
        attempts: row.attempts,
        solved: row.solved,
        last_result: row.last_result,
        step: row.step,
        due_at: row.due_at,
        retired: row.retired,
        rating: p.rating,
        source_url: p.source_url,
        external_id: p.external_id,
    }
}

/// The puzzles of a source (`game` or `lichess`).
#[tauri::command]
pub async fn puzzles_list(app: AppHandle, source: String) -> CmdResult<Vec<PuzzleItem>> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&app)?;
        let rows = store.puzzle_rows(&source).map_err(|e| e.to_string())?;
        Ok(rows.into_iter().map(|r| item(&store, r)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The verdict on a move that differs from the solution move.
#[derive(Clone, Debug, Serialize)]
pub struct PuzzleCheck {
    /// As good as the solution move: counted as solved.
    pub accepted: bool,
    /// The move mates (always accepted).
    pub mate: bool,
}

fn position(p: &StoredPuzzle, moves: &[String]) -> Option<Chess> {
    let mut pos: Chess = p.fen.parse::<Fen>().ok()?.into_position(shakmaty::CastlingMode::Standard).ok()?;
    for u in moves {
        let m = u.parse::<UciMove>().ok()?.to_move(&pos).ok()?;
        pos.play_unchecked(m);
    }
    Some(pos)
}

/// Checks `uci` played at solver move `step` (0 = the first; its index in the solution is
/// `2 * step`) against the solution move, with one search of both moves.
fn check(app: &AppHandle, id: i64, step: usize, uci: &str) -> CmdResult<PuzzleCheck> {
    let store = open_store(app)?;
    let p = store.puzzle(id).map_err(|e| e.to_string())?.ok_or("no such puzzle")?;
    let at = 2 * step;
    let expected = p.solution.get(at).ok_or("no such step")?.clone();
    let before = p.solution[..at].to_vec();
    let pos = position(&p, &before).ok_or("the puzzle's line is not legal")?;
    let tried = uci.parse::<UciMove>().ok().and_then(|u| u.to_move(&pos).ok()).ok_or("illegal move")?;
    if uci == expected {
        return Ok(PuzzleCheck { accepted: true, mate: false });
    }
    let mut after = pos.clone();
    after.play_unchecked(tried);
    if after.is_checkmate() {
        return Ok(PuzzleCheck { accepted: true, mate: true });
    }
    let kind = if p.kind == "hold" { Kind::Hold } else { Kind::Win };
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let path = settings.engine.path.clone().or_else(engine::find).ok_or("no engine found")?;
    let err = |e: luft_core::engine::EngineError| e.to_string();
    let mut e = Engine::start(&path, false).map_err(err)?;
    e.set_option("Threads", settings.engine.threads).map_err(err)?;
    e.set_option("Hash", settings.engine.hash_mb).map_err(err)?;
    e.set_option("MultiPV", 2).map_err(err)?;
    e.send("ucinewgame").map_err(err)?;
    e.sync().map_err(err)?;
    e.position(Some(&p.fen), &before).map_err(err)?;
    let result = e.search_among(settings.analysis.depth.nodes(), &[expected.clone(), uci.to_owned()], |_| {}).map_err(err)?;
    let score_of = |m: &str| result.lines.iter().find(|l| l.pv.first().map(String::as_str) == Some(m)).map(|l| l.score);
    let accepted = match (score_of(&expected), score_of(uci)) {
        (Some(s), Some(t)) => puzzle::as_good(kind, s, t),
        _ => false,
    };
    Ok(PuzzleCheck { accepted, mate: false })
}

#[tauri::command]
pub async fn puzzle_check(app: AppHandle, id: i64, step: usize, uci: String) -> CmdResult<PuzzleCheck> {
    let valid = (4..=5).contains(&uci.len()) && uci.bytes().all(|b| b.is_ascii_alphanumeric());
    if !valid {
        return Err("invalid move".into());
    }
    tauri::async_runtime::spawn_blocking(move || check(&app, id, step, &uci)).await.map_err(|e| e.to_string())?
}

/// Where a puzzle stands in the repetition after an attempt, and your rating change.
#[derive(Clone, Debug, Serialize)]
pub struct PuzzleProgress {
    pub step: u8,
    pub due_at: Option<i64>,
    pub retired: bool,
    /// First attempts at Lichess puzzles: your rating before and after.
    pub rating: Option<(i32, i32)>,
}

/// Your puzzle rating as the screen shows it.
#[derive(Clone, Debug, Serialize)]
pub struct RatingView {
    pub rating: i32,
    pub deviation: i32,
    /// "1500?" while the deviation is high.
    pub provisional: bool,
    /// Started from your Lichess puzzle rating.
    pub from_lichess: bool,
    /// Rated attempts so far.
    pub games: u32,
}

fn view(s: RatingState) -> RatingView {
    RatingView {
        rating: s.rating.rating.round() as i32,
        deviation: s.rating.deviation.round() as i32,
        provisional: s.rating.provisional(),
        from_lichess: s.from_lichess,
        games: s.games,
    }
}

/// Your rating; the first time it is started: from your Lichess puzzle rating when that
/// account has 50 puzzles or more there, else at 1500 with a high deviation. If Lichess cannot
/// be reached, 1500 is used for now and nothing is stored, so the next time asks again.
fn current_rating(app: &AppHandle, store: &mut Store) -> CmdResult<RatingState> {
    if let Some(state) = store.puzzle_rating().map_err(|e| e.to_string())? {
        return Ok(state);
    }
    let state = app.state::<AppState>();
    let account = state.settings.lock().map_err(|e| e.to_string())?.accounts.lichess.clone();
    let perf = match account {
        Some(name) => match Lichess::new(state.http.clone()).puzzle_perf(&name) {
            Ok(perf) => perf,
            Err(e) => {
                eprintln!("[puzzles] Lichess puzzle rating not available: {e:?}");
                return Ok(RatingState { rating: Rating::START, from_lichess: false, games: 0 });
            }
        },
        None => None,
    };
    let (start, from_lichess) = rating::start(perf.map(|p| (p.rating, p.deviation, p.games)));
    store.start_puzzle_rating(start, from_lichess, now_ms()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn puzzle_rating(app: AppHandle) -> CmdResult<RatingView> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut store = open_store(&app)?;
        current_rating(&app, &mut store).map(view)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The screen's filters and difficulty for the next Lichess puzzle.
#[derive(Clone, Debug, Deserialize)]
pub struct NextLichess {
    pub kinds: Vec<String>,
    pub colors: Vec<String>,
    pub phases: Vec<String>,
    pub theme: Option<String>,
    /// -1 easier, 0 normal, 1 harder (-300 / 0 / +300).
    pub difficulty: i32,
}

/// A new Lichess puzzle near your rating that you have not seen, taken into your set; `None`
/// when none passes the filters.
#[tauri::command]
pub async fn puzzle_next_lichess(app: AppHandle, pick: NextLichess) -> CmdResult<Option<PuzzleItem>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let catalogue = Catalogue::open(&state.paths.lichess_puzzles_file()).map_err(|e| e.to_string())?.ok_or("the Lichess puzzles are not downloaded")?;
        let mut store = open_store(&app)?;
        let you = current_rating(&app, &mut store)?;
        let mut seen = store.lichess_seen().map_err(|e| e.to_string())?;
        let white = match pick.colors.as_slice() {
            [c] => Some(c == "white"),
            _ => None,
        };
        let query = Pick {
            target: you.rating.rating.round() as i32 + pick.difficulty.clamp(-1, 1) * DIFFICULTY_OFFSET,
            kinds: pick.kinds,
            white,
            phases: pick.phases,
            theme: pick.theme.filter(|t| !t.is_empty()),
            first_band: None,
        };
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
        // A puzzle whose position is already in your set from another one is skipped.
        for attempt in 0..8u64 {
            let Some(found) = catalogue.pick(&query, &|id| seen.contains(id), seed.wrapping_mul(attempt + 1)).map_err(|e| e.to_string())? else {
                return Ok(None);
            };
            if let Some(id) = store.add_lichess_puzzle(&found, now_ms()).map_err(|e| e.to_string())? {
                let puzzle = store.puzzle(id).map_err(|e| e.to_string())?.ok_or("the puzzle was not stored")?;
                let row = PuzzleRow { puzzle, attempts: 0, solved: 0, last_result: None, last_at: None, step: 0, due_at: None, retired: false };
                return Ok(Some(item(&store, row)));
            }
            seen.insert(found.id);
        }
        Ok(None)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens a Lichess puzzle's game in the system browser (never in Luft's WebViews).
#[tauri::command]
pub fn puzzle_open_source(app: AppHandle, id: i64) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let store = open_store(&app)?;
    let url = store.puzzle(id).map_err(|e| e.to_string())?.and_then(|p| p.source_url).ok_or("no web page for this puzzle")?;
    if !url.starts_with("https://lichess.org/") {
        return Err("not a Lichess address".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// The themes the Lichess catalogue knows (empty without it), for the theme filter.
#[tauri::command]
pub fn lichess_themes(app: AppHandle) -> Vec<String> {
    let state = app.state::<AppState>();
    Catalogue::open(&state.paths.lichess_puzzles_file()).ok().flatten().and_then(|c| c.themes().ok()).unwrap_or_default()
}

/// Records an attempt (`solved`, `hint` or `failed`) and returns the puzzle's new progress.
#[tauri::command]
pub async fn puzzle_attempt(app: AppHandle, id: i64, result: String, seconds: Option<u32>) -> CmdResult<PuzzleProgress> {
    if !matches!(result.as_str(), "solved" | "mistake" | "hint" | "failed") {
        return Err("invalid result".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut store = open_store(&app)?;
        let r = store.record_puzzle_attempt(id, &result, seconds, now_ms()).map_err(|e| e.to_string())?.ok_or("invalid result")?;
        Ok(PuzzleProgress {
            step: r.progress.step,
            due_at: r.progress.due_at,
            retired: r.retired,
            rating: r.rating.map(|(a, b)| (a.rating.round() as i32, b.rating.round() as i32)),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A theme behind your mistakes and how often you allowed it and missed it.
#[derive(Clone, Debug, Serialize)]
pub struct WeakTheme {
    pub theme: String,
    pub allowed: u32,
    pub missed: u32,
}

/// A theme must come up this often to be suggested.
const WEAK_MIN: u32 = 3;

/// Your weak motifs: the themes behind the mistakes, misses and blunders of
/// your analyzed games, most frequent first. Computed from the stored analyses on each call,
/// like the explanations (nothing is stored); finished games only.
#[tauri::command]
pub async fn puzzle_weak_themes(app: AppHandle) -> CmdResult<Vec<WeakTheme>> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&app)?;
        let err = |e: luft_store::StoreError| e.to_string();
        let started = std::time::Instant::now();
        let ids = store.analyzed_user_games().map_err(err)?;
        let mut counts = BTreeMap::new();
        for id in &ids {
            let (Some(detail), Some(stored)) = (store.game_detail(*id).map_err(err)?, store.load_review(*id).map_err(err)?) else { continue };
            let (Some(review), Some(user)) = (stored.review.as_ref(), detail.game.user_color.as_deref().and_then(Side::from_id)) else { continue };
            let moves: Vec<String> = detail.moves.iter().map(|m| m.uci.clone()).collect();
            let facts = explain_game(detail.initial_fen.as_deref(), detail.game.variant == "chess960", &moves, review, &stored.lines);
            weak::add_game(&mut counts, review, &facts, user);
        }
        eprintln!("[puzzles] weak motifs from {} games in {} ms", ids.len(), started.elapsed().as_millis());
        Ok(weak::ranked(&counts, WEAK_MIN).into_iter().map(|(theme, c)| WeakTheme { theme: theme.to_owned(), allowed: c.allowed, missed: c.missed }).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}
