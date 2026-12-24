//! Which of a coach's written lines were said where (migration 14): a game opened again reads the
//! same, and a new game takes the lines that were not said for longest.

use std::collections::BTreeMap;

use rusqlite::params;
use serde::Serialize;

use crate::{Result, Store};

/// Line ids by move (ply).
pub type SaidLines = BTreeMap<u32, Vec<String>>;

/// What a coach said before a game is read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CoachPast {
    /// In this game, when it was opened before.
    pub said: SaidLines,
    /// Every line said in other games, and when last: higher is later.
    pub last: BTreeMap<String, i64>,
}

impl Store {
    pub fn coach_past(&self, game_id: i64, coach: &str) -> Result<CoachPast> {
        let mut past = CoachPast::default();
        let mut stmt = self.conn.prepare("SELECT ply, line FROM coach_lines WHERE game_id = ?1 AND coach = ?2 ORDER BY ply, line")?;
        for row in stmt.query_map(params![game_id, coach], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))? {
            let (ply, line) = row?;
            past.said.entry(ply).or_default().push(line);
        }
        let mut stmt = self.conn.prepare("SELECT line, MAX(seq) FROM coach_lines WHERE coach = ?2 AND game_id <> ?1 GROUP BY line")?;
        for row in stmt.query_map(params![game_id, coach], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (line, seq) = row?;
            past.last.insert(line, seq);
        }
        Ok(past)
    }

    /// Keeps what the coach says in a game, in place of what was kept for it before.
    pub fn remember_coach_lines(&self, game_id: i64, coach: &str, said: &SaidLines) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM coach_lines WHERE coach = ?1", [coach], |r| r.get(0))?;
        tx.execute("DELETE FROM coach_lines WHERE game_id = ?1 AND coach = ?2", params![game_id, coach])?;
        {
            let mut insert = tx.prepare("INSERT OR IGNORE INTO coach_lines (game_id, coach, ply, line, seq) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for (ply, lines) in said {
                for line in lines {
                    insert.execute(params![game_id, coach, ply, line, seq])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A database without the games themselves: only the lines matter here.
    fn store() -> Store {
        let store = Store::open_in_memory().unwrap();
        store.conn.pragma_update(None, "foreign_keys", false).unwrap();
        store
    }

    fn said(lines: &[(u32, &str)]) -> SaidLines {
        let mut out = SaidLines::new();
        for (ply, line) in lines {
            out.entry(*ply).or_default().push((*line).to_owned());
        }
        out
    }

    #[test]
    fn a_game_keeps_its_lines_and_other_games_know_when_each_was_said() {
        let store = store();
        assert_eq!(store.coach_past(1, "burl").unwrap(), CoachPast::default());
        let first = said(&[(5, "hanging.1"), (9, "takes.2")]);
        store.remember_coach_lines(1, "burl", &first).unwrap();
        store.remember_coach_lines(2, "burl", &said(&[(3, "takes.2"), (3, "tails.good.1")])).unwrap();
        // The game itself: what was said, and only the other game's order.
        let past = store.coach_past(1, "burl").unwrap();
        assert_eq!(past.said, first);
        assert_eq!(past.last.keys().map(String::as_str).collect::<Vec<_>>(), ["tails.good.1", "takes.2"]);
        // A third game: the line of the second game is the more recent one.
        let past = store.coach_past(3, "burl").unwrap();
        assert!(past.said.is_empty());
        assert!(past.last["takes.2"] > past.last["hanging.1"]);
        // Each coach has a memory of its own.
        assert_eq!(store.coach_past(1, "mila").unwrap(), CoachPast::default());
    }

    #[test]
    fn keeping_a_game_again_replaces_its_lines() {
        let store = store();
        store.remember_coach_lines(1, "mila", &said(&[(5, "hanging.1"), (9, "takes.2")])).unwrap();
        store.remember_coach_lines(1, "mila", &said(&[(5, "hanging.1")])).unwrap();
        assert_eq!(store.coach_past(1, "mila").unwrap().said, said(&[(5, "hanging.1")]));
    }
}
