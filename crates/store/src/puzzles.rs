//! Puzzles: those built from the user's games, and which games were scanned for them;
//! also the Lichess puzzles you were shown, and your puzzle rating.

use std::collections::HashSet;

use luft_core::{
    puzzle::{
        Puzzle,
        lichess::{self, Catalogued},
        rating::{self, Rating},
        repetition::{self, Outcome, Progress},
    },
    uci::Score,
};
use rusqlite::{OptionalExtension, params};

use crate::{Result, Store};

/// A puzzle from a game, ready to store.
pub struct GamePuzzle<'a> {
    /// Position index in the game (0 = start).
    pub position_index: usize,
    pub fen: String,
    /// The FEN without move counters: the same position from another game is not stored twice.
    pub position_key: String,
    pub phase: &'a str,
    pub puzzle: &'a Puzzle,
}

/// A stored puzzle as read back.
#[derive(Clone, Debug)]
pub struct StoredPuzzle {
    pub id: i64,
    pub game_id: Option<i64>,
    pub position_index: Option<usize>,
    pub fen: String,
    /// UCI moves: solver, reply, …, solver.
    pub solution: Vec<String>,
    pub kind: String,
    pub themes: Vec<String>,
    pub phase: Option<String>,
    pub score_cp: Option<i32>,
    pub score_mate: Option<i32>,
    /// The proven reason (a fact of the move explanations, as JSON).
    pub reason: Option<String>,
    pub generator_version: Option<u32>,
    pub nodes: Option<u64>,
    /// `game` or `lichess`.
    pub source: String,
    /// Lichess: the puzzle's id, the opponent's move before the position, the game on the
    /// web, and the puzzle's rating.
    pub external_id: Option<String>,
    pub last_move: Option<String>,
    pub source_url: Option<String>,
    pub rating: Option<i32>,
    pub rating_deviation: Option<i32>,
}

/// What an attempt changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttemptResult {
    pub progress: Progress,
    /// A Lichess puzzle: shown once, never repeated.
    pub retired: bool,
    /// Your rating before and after (first attempts at Lichess puzzles only).
    pub rating: Option<(Rating, Rating)>,
}

/// Your current puzzle rating, where it started, and the rated attempts so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RatingState {
    pub rating: Rating,
    /// Taken over from your Lichess puzzle rating.
    pub from_lichess: bool,
    pub games: u32,
}

/// A puzzle with how it went so far.
#[derive(Clone, Debug)]
pub struct PuzzleRow {
    pub puzzle: StoredPuzzle,
    pub attempts: u32,
    pub solved: u32,
    pub last_result: Option<String>,
    pub last_at: Option<i64>,
    /// Repetition: the step (0 = never tried) and when the puzzle is due again.
    pub step: u8,
    pub due_at: Option<i64>,
    pub retired: bool,
}

/// What a game's scan used and found.
pub struct PuzzleScan {
    pub generator_version: u32,
    pub nodes: u64,
    pub candidates: usize,
}

impl Store {
    /// The newest game with a finished analysis and a known side of the user that has not been
    /// scanned with this generator version and node count.
    pub fn next_puzzle_scan(&self, generator_version: u32, nodes: u64) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT g.id FROM games g
                 WHERE g.user_color IS NOT NULL
                   AND EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.status = 'done')
                   AND NOT EXISTS (SELECT 1 FROM puzzle_scans s WHERE s.game_id = g.id
                                   AND s.generator_version = ?1 AND s.nodes = ?2)
                 ORDER BY g.played_at DESC, g.id DESC LIMIT 1",
                params![generator_version, nodes as i64],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Your games (the side you played known) with a finished analysis, newest first: the
    /// source of your weak motifs.
    pub fn analyzed_user_games(&self) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id FROM games g
             WHERE g.user_color IS NOT NULL
               AND EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.status = 'done')
             ORDER BY g.played_at DESC, g.id DESC",
        )?;
        let ids = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(ids)
    }

    /// Games still to scan (for the status).
    pub fn puzzle_scan_backlog(&self, generator_version: u32, nodes: u64) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM games g
             WHERE g.user_color IS NOT NULL
               AND EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.status = 'done')
               AND NOT EXISTS (SELECT 1 FROM puzzle_scans s WHERE s.game_id = g.id
                               AND s.generator_version = ?1 AND s.nodes = ?2)",
            params![generator_version, nodes as i64],
            |r| r.get(0),
        )?)
    }

    /// Games already scanned with this generator version and node count (for the progress).
    pub fn puzzle_scans_done(&self, generator_version: u32, nodes: u64) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM puzzle_scans WHERE generator_version = ?1 AND nodes = ?2",
            params![generator_version, nodes as i64],
            |r| r.get(0),
        )?)
    }

    /// Stores a game's puzzles and records the scan. A position already stored from another game
    /// is skipped; one from this game is updated (a newer generator), keeping its progress.
    /// Puzzles found by earlier scans and not found now stay. Returns how many were new.
    pub fn save_puzzle_scan(&mut self, game_id: i64, scan: &PuzzleScan, puzzles: &[GamePuzzle<'_>], now: i64) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut added = 0;
        for p in puzzles {
            let (cp, mate) = match p.puzzle.score {
                Score::Cp(cp) => (Some(cp), None),
                Score::Mate(n) => (None, Some(n)),
            };
            let known: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM puzzles WHERE source = 'game' AND position_key = ?1)",
                params![p.position_key],
                |r| r.get(0),
            )?;
            let reason = p.puzzle.reason.as_ref().and_then(|r| serde_json::to_string(r).ok());
            let changed = tx.execute(
                "INSERT INTO puzzles (source, game_id, position_index, fen, position_key, solution, kind, themes,
                     phase, score_cp, score_mate, generator_version, nodes, created_at, reason)
                 VALUES ('game', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT (source, position_key) DO UPDATE SET
                     solution = excluded.solution, kind = excluded.kind, themes = excluded.themes,
                     score_cp = excluded.score_cp, score_mate = excluded.score_mate, reason = excluded.reason,
                     generator_version = excluded.generator_version, nodes = excluded.nodes
                 WHERE puzzles.game_id = excluded.game_id",
                params![
                    game_id,
                    p.position_index as i64,
                    p.fen,
                    p.position_key,
                    p.puzzle.solution.join(" "),
                    p.puzzle.kind.id(),
                    p.puzzle.themes.join(" "),
                    p.phase,
                    cp,
                    mate,
                    scan.generator_version,
                    scan.nodes as i64,
                    now,
                    reason,
                ],
            )?;
            added += usize::from(changed > 0 && !known);
        }
        // Puzzles of this game from an older generator that its rules no longer give go, unless
        // they have been tried (their history stays). The same generator with other nodes keeps
        // what it found.
        let keep: Vec<&str> = puzzles.iter().map(|p| p.position_key.as_str()).collect();
        let mut stmt = tx.prepare(
            "SELECT id, position_key FROM puzzles p WHERE source = 'game' AND game_id = ?1 AND generator_version < ?2
               AND NOT EXISTS (SELECT 1 FROM puzzle_attempts a WHERE a.puzzle_id = p.id)",
        )?;
        let old: Vec<(i64, String)> = stmt.query_map(params![game_id, scan.generator_version], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        drop(stmt);
        for (id, key) in old {
            if !keep.contains(&key.as_str()) {
                tx.execute("DELETE FROM puzzles WHERE id = ?1", params![id])?;
            }
        }
        tx.execute(
            "INSERT INTO puzzle_scans (game_id, generator_version, nodes, candidates, found, scanned_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (game_id) DO UPDATE SET generator_version = ?2, nodes = ?3, candidates = ?4, found = ?5, scanned_at = ?6",
            params![game_id, scan.generator_version, scan.nodes as i64, scan.candidates as i64, puzzles.len() as i64, now],
        )?;
        tx.commit()?;
        Ok(added)
    }

    /// The puzzles from the user's games, newest game first, in game order.
    pub fn game_puzzles(&self) -> Result<Vec<StoredPuzzle>> {
        self.query_puzzles("p.source = 'game'", [])
    }

    /// One puzzle.
    pub fn puzzle(&self, id: i64) -> Result<Option<StoredPuzzle>> {
        Ok(self.query_puzzles("p.id = ?1", [id])?.into_iter().next())
    }

    /// The puzzles of a source with how they went so far, newest game first.
    pub fn puzzle_rows(&self, source: &str) -> Result<Vec<PuzzleRow>> {
        let puzzles = self.query_puzzles("p.source = ?1", [source])?;
        let mut stmt = self.conn.prepare(
            "SELECT COUNT(*), COALESCE(SUM(result = 'solved'), 0),
                    (SELECT result FROM puzzle_attempts b WHERE b.puzzle_id = ?1 ORDER BY at DESC, id DESC LIMIT 1),
                    MAX(at),
                    (SELECT step FROM puzzle_progress WHERE puzzle_id = ?1),
                    (SELECT due_at FROM puzzle_progress WHERE puzzle_id = ?1),
                    (SELECT retired FROM puzzle_progress WHERE puzzle_id = ?1)
             FROM puzzle_attempts WHERE puzzle_id = ?1",
        )?;
        puzzles
            .into_iter()
            .map(|puzzle| {
                let (attempts, solved, last_result, last_at, step, due_at, retired) = stmt.query_row([puzzle.id], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get::<_, Option<u8>>(4)?.unwrap_or(0),
                        r.get(5)?,
                        r.get::<_, Option<bool>>(6)?.unwrap_or(false),
                    ))
                })?;
                Ok(PuzzleRow { puzzle, attempts, solved, last_result, last_at, step, due_at, retired })
            })
            .collect()
    }

    /// Records one attempt — `solved` (no wrong move, no hint), `mistake` (a wrong move first,
    /// no hint), `hint` (the piece shown), `failed` (the move or the solution shown) — and moves
    /// a puzzle from your games on in the repetition. A Lichess puzzle is retired: shown once,
    /// never repeated. The first attempt at a Lichess puzzle is rated, a win
    /// only when solved cleanly. `None` for an unknown result or puzzle.
    pub fn record_puzzle_attempt(&mut self, puzzle_id: i64, result: &str, seconds: Option<u32>, now: i64) -> Result<Option<AttemptResult>> {
        let Some(outcome) = Outcome::parse(result) else { return Ok(None) };
        let tx = self.conn.transaction()?;
        let Some((source, puzzle_rating, puzzle_deviation, tried)) = tx
            .query_row(
                "SELECT source, rating, rating_deviation, (SELECT COUNT(*) FROM puzzle_attempts a WHERE a.puzzle_id = p.id) FROM puzzles p WHERE id = ?1",
                [puzzle_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<f64>>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, u32>(3)?)),
            )
            .optional()?
        else {
            return Ok(None);
        };
        let first_lichess = source == "lichess" && tried == 0;
        tx.execute(
            "INSERT INTO puzzle_attempts (puzzle_id, at, result, seconds) VALUES (?1, ?2, ?3, ?4)",
            params![puzzle_id, now, result, seconds],
        )?;
        let before = tx
            .query_row("SELECT step, due_at FROM puzzle_progress WHERE puzzle_id = ?1", [puzzle_id], |r| {
                Ok(Progress { step: r.get(0)?, due_at: r.get(1)? })
            })
            .optional()?
            .unwrap_or_default();
        // Lichess puzzles are shown once.
        let retired = source == "lichess";
        let next = if retired { Progress::default() } else { repetition::after(before, outcome, now) };
        tx.execute(
            "INSERT INTO puzzle_progress (puzzle_id, step, due_at, last_at, retired) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (puzzle_id) DO UPDATE SET step = excluded.step, due_at = excluded.due_at, last_at = excluded.last_at, retired = excluded.retired",
            params![puzzle_id, next.step, next.due_at, now, retired],
        )?;
        let mut change = None;
        if let (true, Some(p)) = (first_lichess, puzzle_rating) {
            let you = current_rating(&tx)?.map_or(Rating::START, |s| s.rating);
            let won = outcome == Outcome::Solved;
            let new = rating::after(you, p, puzzle_deviation.unwrap_or(rating::START_DEVIATION), won);
            tx.execute(
                "INSERT INTO puzzle_rating (at, rating, deviation, volatility, kind, puzzle_id, won) VALUES (?1, ?2, ?3, ?4, 'attempt', ?5, ?6)",
                params![now, new.rating, new.deviation, new.volatility, puzzle_id, won],
            )?;
            change = Some((you, new));
        }
        tx.commit()?;
        Ok(Some(AttemptResult { progress: next, retired, rating: change }))
    }

    /// Your puzzle rating; `None` before it was started.
    pub fn puzzle_rating(&self) -> Result<Option<RatingState>> {
        current_rating(&self.conn)
    }

    /// Starts your puzzle rating (once): from Lichess or the default start.
    pub fn start_puzzle_rating(&mut self, start: Rating, from_lichess: bool, now: i64) -> Result<RatingState> {
        if let Some(state) = current_rating(&self.conn)? {
            return Ok(state);
        }
        self.conn.execute(
            "INSERT INTO puzzle_rating (at, rating, deviation, volatility, kind) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now, start.rating, start.deviation, start.volatility, if from_lichess { "lichess" } else { "start" }],
        )?;
        Ok(RatingState { rating: start, from_lichess, games: 0 })
    }

    /// The ids of the Lichess puzzles already in your set (never picked again).
    pub fn lichess_seen(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT external_id FROM puzzles WHERE source = 'lichess' AND external_id IS NOT NULL")?;
        let ids = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(ids)
    }

    /// Takes a Lichess puzzle into your set (when it is first shown) and returns its id;
    /// `None` when the same position is already there from another Lichess puzzle.
    pub fn add_lichess_puzzle(&mut self, p: &Catalogued, now: i64) -> Result<Option<i64>> {
        let key = p.fen.splitn(5, ' ').take(4).collect::<Vec<_>>().join(" ");
        let kind = match lichess::kind_of(&p.themes) {
            luft_core::puzzle::Kind::Win => "win",
            luft_core::puzzle::Kind::Hold => "hold",
        };
        self.conn.execute(
            "INSERT INTO puzzles (source, external_id, fen, position_key, solution, kind, themes, phase, rating, rating_deviation,
                                  last_move, source_url, created_at)
             VALUES ('lichess', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT DO NOTHING",
            params![
                p.id,
                p.fen,
                key,
                p.solution.join(" "),
                kind,
                p.themes.join(" "),
                lichess::phase_of(&p.themes),
                p.rating,
                p.deviation,
                p.last_move,
                format!("https://lichess.org/{}", p.game),
                now
            ],
        )?;
        Ok(self
            .conn
            .query_row("SELECT id FROM puzzles WHERE source = 'lichess' AND external_id = ?1", [&p.id], |r| r.get(0))
            .optional()?)
    }

    fn query_puzzles<P: rusqlite::Params>(&self, filter: &str, params: P) -> Result<Vec<StoredPuzzle>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT p.id, p.game_id, p.position_index, p.fen, p.solution, p.kind, p.themes, p.phase, p.score_cp, p.score_mate,
                    p.reason, p.generator_version, p.nodes, p.source, p.external_id, p.last_move, p.source_url, p.rating,
                    p.rating_deviation
             FROM puzzles p LEFT JOIN games g ON g.id = p.game_id
             WHERE {filter}
             ORDER BY g.played_at DESC, p.game_id DESC, p.position_index, p.created_at DESC, p.id DESC"
        ))?;
        let words = |s: String| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let rows = stmt.query_map(params, |r| {
            Ok(StoredPuzzle {
                id: r.get(0)?,
                game_id: r.get(1)?,
                position_index: r.get::<_, Option<i64>>(2)?.map(|i| i as usize),
                fen: r.get(3)?,
                solution: words(r.get(4)?),
                kind: r.get(5)?,
                themes: words(r.get(6)?),
                phase: r.get(7)?,
                score_cp: r.get(8)?,
                score_mate: r.get(9)?,
                reason: r.get(10)?,
                generator_version: r.get(11)?,
                nodes: r.get::<_, Option<i64>>(12)?.map(|n| n as u64),
                source: r.get(13)?,
                external_id: r.get(14)?,
                last_move: r.get(15)?,
                source_url: r.get(16)?,
                rating: r.get(17)?,
                rating_deviation: r.get(18)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Puzzles stored, by source (`game`, later `lichess`).
    pub fn puzzle_count(&self, source: &str) -> Result<u32> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM puzzles WHERE source = ?1", params![source], |r| r.get(0))?)
    }
}

/// The latest rating row, with the number of rated attempts.
fn current_rating(conn: &rusqlite::Connection) -> Result<Option<RatingState>> {
    Ok(conn
        .query_row(
            "SELECT rating, deviation, volatility,
                    (SELECT kind FROM puzzle_rating WHERE kind != 'attempt' ORDER BY id LIMIT 1),
                    (SELECT COUNT(*) FROM puzzle_rating WHERE kind = 'attempt')
             FROM puzzle_rating ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok(RatingState {
                    rating: Rating { rating: r.get(0)?, deviation: r.get(1)?, volatility: r.get(2)? },
                    from_lichess: r.get::<_, Option<String>>(3)?.as_deref() == Some("lichess"),
                    games: r.get(4)?,
                })
            },
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use luft_core::puzzle::{Kind, Puzzle};

    use super::*;

    fn game(store: &Store) -> i64 {
        store
            .conn
            .execute_batch(
                "INSERT INTO games (source, source_id, imported_via, pgn, variant, white_name, black_name, result, termination,
                     played_at, ply_count, imported_at, user_color)
                 VALUES ('pgn', 'x1', 'file', '1. e4 *', 'standard', 'A', 'B', '1-0', 'normal', 1, 1, 1, 'white');",
            )
            .unwrap();
        store.conn.last_insert_rowid()
    }

    #[test]
    fn a_scan_stores_puzzles_once() {
        let mut store = Store::open_in_memory().unwrap();
        let id = game(&store);
        let p = Puzzle { kind: Kind::Win, solution: vec!["e2e4".into()], themes: vec!["fork".into(), "oneMove".into()], score: Score::Cp(400), end_score: Score::Cp(400), reason: None };
        let gp = |i: usize, key: &str| GamePuzzle { position_index: i, fen: format!("{key} 0 1"), position_key: key.into(), phase: "opening", puzzle: &p };
        let scan = PuzzleScan { generator_version: 1, nodes: 8_000_000, candidates: 3 };
        // The same position twice (a repetition, or another game): stored once.
        assert_eq!(store.save_puzzle_scan(id, &scan, &[gp(4, "k1"), gp(8, "k1"), gp(12, "k2")], 10).unwrap(), 2);
        assert_eq!(store.puzzle_count("game").unwrap(), 2);
        // Scanned: not offered again with the same version and nodes; with other nodes it is.
        assert_eq!(store.next_puzzle_scan(1, 8_000_000).unwrap(), None);
        assert_eq!(store.next_puzzle_scan(1, 4_000_000).unwrap(), None, "no finished analysis: never offered");
        assert_eq!(store.save_puzzle_scan(id, &scan, &[gp(12, "k2")], 20).unwrap(), 0);
        // A newer generator updates the puzzle of the same game in place, with its reason.
        let with = Puzzle { reason: Some(luft_core::explain::Fact::EvalSwing { best: Score::Cp(400), played: Score::Cp(0) }), ..p.clone() };
        let gp2 = GamePuzzle { position_index: 12, fen: "k2 0 1".into(), position_key: "k2".into(), phase: "opening", puzzle: &with };
        assert_eq!(store.save_puzzle_scan(id, &scan, &[gp2], 30).unwrap(), 0);
        let (count, reason): (u32, Option<String>) =
            store.conn.query_row("SELECT COUNT(*), MAX(reason) FROM puzzles WHERE position_key = 'k2'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(count, 1);
        let listed = store.game_puzzles().unwrap();
        assert_eq!(listed.len(), 2);
        // A newer generator that no longer finds k1 removes it (never tried); k2 stays.
        let newer = PuzzleScan { generator_version: 2, nodes: 8_000_000, candidates: 1 };
        store.save_puzzle_scan(id, &newer, &[GamePuzzle { position_index: 12, fen: "k2 0 1".into(), position_key: "k2".into(), phase: "opening", puzzle: &p }], 40).unwrap();
        let keys: Vec<String> = store.game_puzzles().unwrap().into_iter().map(|p| p.fen).collect();
        assert_eq!(keys, ["k2 0 1"]);
        let id2 = store.game_puzzles().unwrap()[0].id;
        store.record_puzzle_attempt(id2, "mistake", Some(30), 50).unwrap();
        store.record_puzzle_attempt(id2, "solved", Some(12), 60).unwrap();
        let rows = store.puzzle_rows("game").unwrap();
        assert_eq!((rows[0].attempts, rows[0].solved, rows[0].last_result.as_deref(), rows[0].last_at), (2, 1, Some("solved"), Some(60)));
        assert!(!rows[0].retired);
        // The wrong move put it at step 1 (one day); solving it again before then changes nothing.
        assert_eq!((rows[0].step, rows[0].due_at), (1, Some(50 + 24 * 60 * 60 * 1000)));
        assert_eq!(store.puzzle(id2).unwrap().map(|p| p.solution), Some(vec!["e2e4".to_string()]));
        assert_eq!((listed[0].position_index, listed[0].themes.as_slice()), (Some(4), ["fork".to_string(), "oneMove".to_string()].as_slice()));
        assert!(reason.is_some_and(|r| r.contains("evalSwing")));
    }

    #[test]
    fn lichess_puzzles_are_rated_once_and_never_repeated() {
        let mut store = Store::open_in_memory().unwrap();
        let puzzle = |id: &str, fen: &str| Catalogued {
            id: id.into(),
            fen: fen.into(),
            last_move: "e8d7".into(),
            solution: vec!["a2e6".into(), "d7d8".into(), "f7f8".into()],
            white: true,
            rating: 1500,
            deviation: 75,
            popularity: 90,
            plays: 500,
            themes: vec!["mate".into(), "middlegame".into()],
            game: "yyznGmXs/black#34".into(),
        };
        assert_eq!(store.puzzle_rating().unwrap(), None);
        store.start_puzzle_rating(Rating::START, false, 1).unwrap();
        let a = store.add_lichess_puzzle(&puzzle("aaaaa", "8/8/8/8/8/8/8/K6k w - - 0 1"), 10).unwrap().unwrap();
        // The same puzzle again: the same row.
        assert_eq!(store.add_lichess_puzzle(&puzzle("aaaaa", "8/8/8/8/8/8/8/K6k w - - 0 1"), 11).unwrap(), Some(a));
        // Another puzzle with the same position is not stored twice.
        assert_eq!(store.add_lichess_puzzle(&puzzle("bbbbb", "8/8/8/8/8/8/8/K6k w - - 0 1"), 12).unwrap(), None);
        let b = store.add_lichess_puzzle(&puzzle("ccccc", "8/8/8/8/8/8/8/K5k1 w - - 0 1"), 13).unwrap().unwrap();
        assert_eq!(store.lichess_seen().unwrap(), HashSet::from(["aaaaa".to_string(), "ccccc".to_string()]));

        let won = store.record_puzzle_attempt(a, "solved", Some(5), 100).unwrap().unwrap();
        assert!(won.retired);
        let (before, after) = won.rating.unwrap();
        assert!(after.rating > before.rating);
        // Solved after a wrong move: a loss for the rating, and not repeated either.
        let lost = store.record_puzzle_attempt(b, "mistake", Some(9), 200).unwrap().unwrap();
        assert!(lost.retired && lost.progress.due_at.is_none());
        assert!(lost.rating.unwrap().1.rating < after.rating);
        // A second attempt is not rated.
        let again = store.record_puzzle_attempt(b, "solved", Some(4), 300).unwrap().unwrap();
        assert_eq!(again.rating, None);
        let state = store.puzzle_rating().unwrap().unwrap();
        assert_eq!((state.games, state.from_lichess), (2, false));
        let rows = store.puzzle_rows("lichess").unwrap();
        assert!(rows.iter().all(|r| r.retired && r.due_at.is_none()));
        let row = rows.iter().find(|r| r.puzzle.id == a).unwrap();
        assert_eq!((row.puzzle.last_move.as_deref(), row.puzzle.rating, row.puzzle.phase.as_deref()), (Some("e8d7"), Some(1500), Some("middlegame")));
        assert_eq!(row.puzzle.source_url.as_deref(), Some("https://lichess.org/yyznGmXs/black#34"));
    }
}
