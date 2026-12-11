//! Endgame practice (migration 11): progress and attempts per drill, with the puzzles'
//! repetition (1, 3, 7, 21, 60 days).

use std::collections::HashMap;

use luft_core::puzzle::repetition::{self, Outcome, Progress};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Result, Store, StoreError};

/// Where a drill stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct EndgameProgress {
    pub attempts: u32,
    pub solved: u32,
    pub last_result: Option<String>,
    pub step: u8,
    pub due_at: Option<i64>,
    pub best_moves: Option<u32>,
}

/// One finished attempt.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct EndgameAttempt {
    pub drill: String,
    /// `solved`, `mistake`, `hint` or `failed`.
    pub result: String,
    /// How it ended: `mate`, `promoted`, `captured`, `dead_draw`, `held`, `too_slow`, `shown`, `ended`.
    pub reason: String,
    pub moves: u32,
    pub optimum: Option<u32>,
    pub seconds: Option<u32>,
}

/// One of your own positions (checkpoint 3): a move you played that changed the result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EndgamePosition {
    pub id: i64,
    pub game_id: i64,
    /// Your move's half-move in the game, counting it.
    pub ply: u32,
    /// The position before it.
    pub fen: String,
    /// `mate`, `win` or `draw`.
    pub goal: String,
    /// Your move (UCI).
    pub played: String,
    pub found_at: i64,
}

/// A game as the endgame scan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanGame {
    pub id: i64,
    pub user_color: String,
    pub chess960: bool,
    pub initial_fen: Option<String>,
    /// UCI, in order.
    pub moves: Vec<String>,
}

const REASONS: [&str; 8] = ["mate", "promoted", "captured", "dead_draw", "held", "too_slow", "shown", "ended"];
/// Reasons that reach the goal.
const REACHED: [&str; 5] = ["mate", "promoted", "captured", "dead_draw", "held"];

impl Store {
    /// Every drill's progress, by drill id.
    pub fn endgame_progress(&self) -> Result<HashMap<String, EndgameProgress>> {
        let mut stmt = self.conn.prepare("SELECT drill, attempts, solved, last_result, step, due_at, best_moves FROM endgame_progress")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                EndgameProgress { attempts: r.get(1)?, solved: r.get(2)?, last_result: r.get(3)?, step: r.get(4)?, due_at: r.get(5)?, best_moves: r.get(6)? },
            ))
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Records an attempt and moves the drill on in the repetition.
    pub fn record_endgame_attempt(&mut self, a: &EndgameAttempt, now: i64) -> Result<EndgameProgress> {
        let Some(outcome) = Outcome::parse(&a.result) else { return Err(StoreError::Corrupt(format!("unknown result {}", a.result))) };
        if !REASONS.contains(&a.reason.as_str()) {
            return Err(StoreError::Corrupt(format!("unknown reason {}", a.reason)));
        }
        let reached = REACHED.contains(&a.reason.as_str());
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO endgame_attempts (drill, at, result, reason, moves, optimum, seconds) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![a.drill, now, a.result, a.reason, a.moves, a.optimum, a.seconds],
        )?;
        let before = tx
            .query_row("SELECT attempts, solved, last_result, step, due_at, best_moves FROM endgame_progress WHERE drill = ?1", [&a.drill], |r| {
                Ok(EndgameProgress { attempts: r.get(0)?, solved: r.get(1)?, last_result: r.get(2)?, step: r.get(3)?, due_at: r.get(4)?, best_moves: r.get(5)? })
            })
            .optional()?
            .unwrap_or_default();
        let next = repetition::after(Progress { step: before.step, due_at: before.due_at }, outcome, now);
        let after = EndgameProgress {
            attempts: before.attempts + 1,
            solved: before.solved + u32::from(reached),
            last_result: Some(a.result.clone()),
            step: next.step,
            due_at: next.due_at,
            best_moves: if reached { Some(before.best_moves.map_or(a.moves, |b| b.min(a.moves))) } else { before.best_moves },
        };
        tx.execute(
            "INSERT INTO endgame_progress (drill, attempts, solved, last_result, step, due_at, best_moves) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (drill) DO UPDATE SET attempts = excluded.attempts, solved = excluded.solved, last_result = excluded.last_result,
                 step = excluded.step, due_at = excluded.due_at, best_moves = excluded.best_moves",
            params![a.drill, after.attempts, after.solved, after.last_result, after.step, after.due_at, after.best_moves],
        )?;
        tx.commit()?;
        Ok(after)
    }
}

impl Store {
    /// Keeps the positions the scan found in a game; a position found before stays as it is.
    pub fn save_endgame_positions(&mut self, game_id: i64, found: &[(u32, String, String, String)], now: i64) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut added = 0;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR IGNORE INTO endgame_positions (game_id, ply, fen, goal, played, found_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (ply, fen, goal, played) in found {
                added += stmt.execute(params![game_id, ply, fen, goal, played, now])?;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    /// Your positions, newest game first.
    pub fn endgame_positions(&self) -> Result<Vec<EndgamePosition>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.game_id, p.ply, p.fen, p.goal, p.played, p.found_at FROM endgame_positions p
             JOIN games g ON g.id = p.game_id ORDER BY g.played_at DESC, p.game_id DESC, p.ply",
        )?;
        let rows = stmt.query_map([], position_row)?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn endgame_position(&self, id: i64) -> Result<Option<EndgamePosition>> {
        Ok(self
            .conn
            .query_row("SELECT id, game_id, ply, fen, goal, played, found_at FROM endgame_positions WHERE id = ?1", [id], position_row)
            .optional()?)
    }

    /// Every game with your color, with its moves, for the scan. One pass over the moves.
    pub fn endgame_scan_games(&self) -> Result<Vec<ScanGame>> {
        let mut games: Vec<ScanGame> = self
            .conn
            .prepare("SELECT id, user_color, variant, initial_fen FROM games WHERE user_color IN ('white', 'black') ORDER BY id")?
            .query_map([], |r| {
                Ok(ScanGame { id: r.get(0)?, user_color: r.get(1)?, chess960: r.get::<_, String>(2)? == "chess960", initial_fen: r.get(3)?, moves: Vec::new() })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let at: HashMap<i64, usize> = games.iter().enumerate().map(|(i, g)| (g.id, i)).collect();
        let mut stmt = self.conn.prepare("SELECT game_id, uci FROM game_moves ORDER BY game_id, ply")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            if let Some(&i) = at.get(&r.get::<_, i64>(0)?) {
                games[i].moves.push(r.get(1)?);
            }
        }
        Ok(games)
    }
}

fn position_row(r: &rusqlite::Row) -> rusqlite::Result<EndgamePosition> {
    Ok(EndgamePosition { id: r.get(0)?, game_id: r.get(1)?, ply: r.get(2)?, fen: r.get(3)?, goal: r.get(4)?, played: r.get(5)?, found_at: r.get(6)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attempt(result: &str, reason: &str, moves: u32) -> EndgameAttempt {
        EndgameAttempt { drill: "mate-q-1".into(), result: result.into(), reason: reason.into(), moves, optimum: Some(7), seconds: Some(40) }
    }

    #[test]
    fn positions_are_kept_once_and_games_come_with_their_moves() {
        let mut s = Store::open_in_memory().unwrap();
        s.conn
            .execute_batch(
                "INSERT INTO games (id, source, source_id, imported_via, pgn, variant, white_name, black_name, result, termination, played_at, ply_count, imported_at, user_color)
                 VALUES (7, 'pgn', 'x1', 'file', '', 'standard', 'A', 'B', '1-0', 'normal', 1, 2, 1, 'black'),
                        (8, 'pgn', 'x2', 'file', '', 'standard', 'A', 'B', '1-0', 'normal', 2, 0, 1, NULL);
                 INSERT INTO game_moves (game_id, ply, san, uci, position_key) VALUES (7, 2, 'e5', 'e7e5', 2), (7, 1, 'e4', 'e2e4', 1);",
            )
            .unwrap();
        let games = s.endgame_scan_games().unwrap();
        assert_eq!(games, vec![ScanGame { id: 7, user_color: "black".into(), chess960: false, initial_fen: None, moves: vec!["e2e4".into(), "e7e5".into()] }], "only games with your color");
        let found = vec![(41, "K7/2R5/6k1/7p/8/8/8/8 w - - 0 1".to_string(), "win".to_string(), "a8b7".to_string())];
        assert_eq!(s.save_endgame_positions(7, &found, 100).unwrap(), 1);
        assert_eq!(s.save_endgame_positions(7, &found, 200).unwrap(), 0, "found again: kept as it was");
        let all = s.endgame_positions().unwrap();
        assert_eq!((all.len(), all[0].ply, all[0].found_at, all[0].played.as_str()), (1, 41, 100, "a8b7"));
        assert_eq!(s.endgame_position(all[0].id).unwrap(), Some(all[0].clone()));
    }

    #[test]
    fn attempts_move_a_drill_on_like_puzzles_and_keep_the_fewest_moves() {
        let mut s = Store::open_in_memory().unwrap();
        let day = 86_400_000;
        let p = s.record_endgame_attempt(&attempt("solved", "mate", 9), 1_000 * day).unwrap();
        assert_eq!((p.attempts, p.solved, p.step, p.due_at, p.best_moves), (1, 1, 1, Some(1_001 * day), Some(9)));
        // Too slow: not reached, back to the first step, the best stays.
        let p = s.record_endgame_attempt(&attempt("failed", "too_slow", 13), 1_002 * day).unwrap();
        assert_eq!((p.attempts, p.solved, p.step, p.best_moves), (2, 1, 1, Some(9)));
        let p = s.record_endgame_attempt(&attempt("mistake", "mate", 8), 1_004 * day).unwrap();
        assert_eq!((p.solved, p.best_moves, p.last_result.as_deref()), (2, Some(8), Some("mistake")));
        assert_eq!(s.endgame_progress().unwrap()["mate-q-1"], p);
        assert!(s.record_endgame_attempt(&attempt("won", "mate", 1), 1).is_err());
        assert!(s.record_endgame_attempt(&attempt("solved", "resigned", 1), 1).is_err());
    }
}
