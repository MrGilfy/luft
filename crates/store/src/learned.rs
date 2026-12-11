//! Learned opening lines (migration 13): lines from the library you are learning, with the
//! repetition of 1, 3, 7, 21 and 60 days. A new line is due at once. A run without a wrong move
//! and without help moves the line up a step; a wrong move, a hint or a shown move brings it back
//! the next day, from the first step. A run before the line is due does not
//! move it up; one that goes wrong still brings it back.

use luft_core::puzzle::repetition::{self, Outcome, Progress};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Result, Store, StoreError};

/// A line to put on the list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct NewLine {
    /// `white` or `black`: the side that chooses the opening, which you play.
    pub side: String,
    /// UCI from the start position.
    pub moves: Vec<String>,
    pub name: String,
    pub eco: String,
    /// The library entry or data family it was learned from.
    pub opening: String,
}

/// A line on the list and where it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LearnedLine {
    pub id: i64,
    pub side: String,
    pub moves: Vec<String>,
    pub name: String,
    pub eco: String,
    pub opening: String,
    pub added_at: i64,
    pub attempts: u32,
    pub last_result: Option<String>,
    pub step: u8,
    pub due_at: Option<i64>,
    /// The last run (ms since the epoch); `None` before the first.
    pub last_at: Option<i64>,
}

/// One run of a line in the drill.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LearnedAttempt {
    pub line_id: i64,
    /// `solved` (no wrong move, no help), `mistake` (a wrong move), `hint` (the piece shown) or
    /// `failed` (the move shown).
    pub result: String,
    pub mistakes: u32,
    pub hints: u32,
    pub seconds: Option<u32>,
    /// Played on against Stockfish after the line.
    pub played_on: bool,
}

const SELECT: &str = "SELECT l.id, l.side, l.moves, l.name, l.eco, l.opening, l.added_at, p.attempts, p.last_result, p.step, p.due_at,
            (SELECT MAX(a.at) FROM learned_attempts a WHERE a.line_id = l.id)
     FROM learned_lines l JOIN learned_progress p ON p.line_id = l.id";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<LearnedLine> {
    let moves: String = r.get(2)?;
    Ok(LearnedLine {
        id: r.get(0)?,
        side: r.get(1)?,
        moves: moves.split_whitespace().map(str::to_owned).collect(),
        name: r.get(3)?,
        eco: r.get(4)?,
        opening: r.get(5)?,
        added_at: r.get(6)?,
        attempts: r.get(7)?,
        last_result: r.get(8)?,
        step: r.get(9)?,
        due_at: r.get(10)?,
        last_at: r.get(11)?,
    })
}

impl Store {
    /// All learned lines, the earliest due first.
    pub fn learned_lines(&self) -> Result<Vec<LearnedLine>> {
        let mut stmt = self.conn.prepare(&format!("{SELECT} ORDER BY p.due_at, l.added_at, l.id"))?;
        let lines = stmt.query_map([], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(lines)
    }

    /// Puts a line on the list, due now. The same line again keeps its progress.
    pub fn add_learned_line(&mut self, line: &NewLine, now: i64) -> Result<LearnedLine> {
        let moves = line.moves.join(" ");
        let tx = self.conn.transaction()?;
        let existing: Option<i64> =
            tx.query_row("SELECT id FROM learned_lines WHERE side = ?1 AND moves = ?2", params![line.side, moves], |r| r.get(0)).optional()?;
        let id = match existing {
            Some(id) => id,
            None => {
                tx.execute(
                    "INSERT INTO learned_lines (side, moves, name, eco, opening, added_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![line.side, moves, line.name, line.eco, line.opening, now],
                )?;
                let id = tx.last_insert_rowid();
                tx.execute("INSERT INTO learned_progress (line_id, due_at) VALUES (?1, ?2)", params![id, now])?;
                id
            }
        };
        let added = tx.query_row(&format!("{SELECT} WHERE l.id = ?1"), [id], row)?;
        tx.commit()?;
        Ok(added)
    }

    /// Records a run and moves the line on in the repetition.
    pub fn record_learned_attempt(&mut self, a: &LearnedAttempt, now: i64) -> Result<LearnedLine> {
        let outcome = match a.result.as_str() {
            "solved" => Outcome::Solved,
            "mistake" | "hint" | "failed" => Outcome::Failed,
            other => return Err(StoreError::Corrupt(format!("unknown result {other}"))),
        };
        let tx = self.conn.transaction()?;
        let (step, due_at): (u8, Option<i64>) =
            tx.query_row("SELECT step, due_at FROM learned_progress WHERE line_id = ?1", [a.line_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let next = repetition::after(Progress { step, due_at }, outcome, now);
        tx.execute(
            "INSERT INTO learned_attempts (line_id, at, result, mistakes, hints, seconds, played_on) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![a.line_id, now, a.result, a.mistakes, a.hints, a.seconds, a.played_on],
        )?;
        tx.execute(
            "UPDATE learned_progress SET attempts = attempts + 1, last_result = ?2, step = ?3, due_at = ?4 WHERE line_id = ?1",
            params![a.line_id, a.result, next.step, next.due_at],
        )?;
        let line = tx.query_row(&format!("{SELECT} WHERE l.id = ?1"), [a.line_id], row)?;
        tx.commit()?;
        Ok(line)
    }

    /// Takes a line off the list, with its progress and attempts.
    pub fn remove_learned_line(&mut self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM learned_lines WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn italian() -> NewLine {
        NewLine {
            side: "white".into(),
            moves: ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4"].map(String::from).to_vec(),
            name: "Italian Game".into(),
            eco: "C50".into(),
            opening: "italian".into(),
        }
    }

    #[test]
    fn a_new_line_is_due_now_and_adding_it_again_keeps_it() {
        let mut store = Store::open_in_memory().unwrap();
        let a = store.add_learned_line(&italian(), 100).unwrap();
        assert_eq!((a.step, a.due_at, a.attempts, a.added_at, a.last_at), (0, Some(100), 0, 100, None));
        assert_eq!(a.moves.len(), 5);
        store.conn.execute("UPDATE learned_progress SET step = 2, due_at = 500 WHERE line_id = ?1", [a.id]).unwrap();
        let again = store.add_learned_line(&italian(), 200).unwrap();
        assert_eq!((again.id, again.step, again.due_at, again.added_at), (a.id, 2, Some(500), 100));
        // The same moves as Black are another line.
        let black = store.add_learned_line(&NewLine { side: "black".into(), ..italian() }, 300).unwrap();
        assert_ne!(black.id, a.id);
        let ids: Vec<i64> = store.learned_lines().unwrap().iter().map(|l| l.id).collect();
        assert_eq!(ids, [black.id, a.id], "the earliest due first");
    }

    #[test]
    fn a_clean_run_steps_up_and_any_help_starts_over_the_next_day() {
        const DAY: i64 = 86_400_000;
        let mut store = Store::open_in_memory().unwrap();
        let a = store.add_learned_line(&italian(), 0).unwrap();
        let run = |result: &str| LearnedAttempt { line_id: a.id, result: result.into(), mistakes: 0, hints: 0, seconds: Some(20), played_on: false };
        let l = store.record_learned_attempt(&run("solved"), 10).unwrap();
        assert_eq!((l.step, l.due_at, l.attempts, l.last_result.as_deref()), (1, Some(10 + DAY), 1, Some("solved")));
        let l = store.record_learned_attempt(&run("solved"), 10 + DAY).unwrap();
        assert_eq!((l.step, l.due_at), (2, Some(10 + 4 * DAY)));
        // Early and clean: nothing moves.
        let l = store.record_learned_attempt(&run("solved"), 10 + 2 * DAY).unwrap();
        assert_eq!((l.step, l.due_at), (2, Some(10 + 4 * DAY)));
        // A wrong move, early or not: tomorrow, from the first step.
        let l = store.record_learned_attempt(&run("mistake"), 10 + 2 * DAY).unwrap();
        assert_eq!((l.step, l.due_at, l.attempts), (1, Some(10 + 3 * DAY), 4));
        let l = store.record_learned_attempt(&run("hint"), 10 + 3 * DAY).unwrap();
        assert_eq!((l.step, l.due_at, l.last_at), (1, Some(10 + 4 * DAY), Some(10 + 3 * DAY)));
        assert!(store.record_learned_attempt(&run("nonsense"), 0).is_err());
    }

    #[test]
    fn removing_a_line_takes_its_progress_and_attempts() {
        let mut store = Store::open_in_memory().unwrap();
        let a = store.add_learned_line(&italian(), 100).unwrap();
        store
            .conn
            .execute("INSERT INTO learned_attempts (line_id, at, result, mistakes, hints, seconds, played_on) VALUES (?1, 1, 'solved', 0, 0, 30, 0)", [a.id])
            .unwrap();
        store.remove_learned_line(a.id).unwrap();
        assert!(store.learned_lines().unwrap().is_empty());
        let left: (i64, i64) = store
            .conn
            .query_row("SELECT (SELECT COUNT(*) FROM learned_progress), (SELECT COUNT(*) FROM learned_attempts)", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(left, (0, 0));
    }
}
