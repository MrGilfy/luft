//! Puzzle runs and theme sets (migration 10): stored once they end.

use std::collections::HashSet;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Result, Store, StoreError};

/// One puzzle of a run or set, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunItem {
    /// A catalogue puzzle (runs).
    pub lichess_id: Option<String>,
    /// A puzzle of your set (theme sets).
    pub puzzle_id: Option<i64>,
    pub rating: Option<i32>,
    /// `solved`, `mistake`, `hint` or `failed`.
    pub result: String,
    pub ms: Option<i64>,
}

/// A finished run or set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    /// `clock3`, `clock5`, `lives` or `theme`.
    pub mode: String,
    pub theme: Option<String>,
    pub started_at: i64,
    pub ended_at: i64,
    pub score: u32,
    pub mistakes: u32,
    pub items: Vec<RunItem>,
}

/// A stored run, without its puzzles.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunSummary {
    pub id: i64,
    pub mode: String,
    pub theme: Option<String>,
    pub started_at: i64,
    pub ended_at: i64,
    pub score: u32,
    pub mistakes: u32,
    /// How many puzzles it showed.
    pub puzzles: u32,
}

const RESULTS: [&str; 4] = ["solved", "mistake", "hint", "failed"];

impl Store {
    /// Stores a finished run with its puzzles; returns its id.
    pub fn save_run(&mut self, run: &RunRecord) -> Result<i64> {
        if run.items.iter().any(|i| !RESULTS.contains(&i.result.as_str())) {
            return Err(StoreError::Corrupt("unknown puzzle result in a run".into()));
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO puzzle_runs (mode, theme, started_at, ended_at, score, mistakes) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![run.mode, run.theme, run.started_at, run.ended_at, run.score, run.mistakes],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut stmt = tx.prepare("INSERT INTO puzzle_run_items (run_id, n, lichess_id, puzzle_id, rating, result, ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
            for (n, i) in run.items.iter().enumerate() {
                stmt.execute(params![id, n as i64, i.lichess_id, i.puzzle_id, i.rating, i.result, i.ms])?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    /// The best score of a mode (theme sets: of a theme); `None` before the first.
    pub fn best_run(&self, mode: &str, theme: Option<&str>) -> Result<Option<u32>> {
        Ok(self
            .conn
            .query_row("SELECT MAX(score) FROM puzzle_runs WHERE mode = ?1 AND theme IS ?2", params![mode, theme], |r| r.get::<_, Option<u32>>(0))
            .optional()?
            .flatten())
    }

    /// The latest runs of a mode (theme sets: of a theme), newest first.
    pub fn recent_runs(&self, mode: &str, theme: Option<&str>, limit: u32) -> Result<Vec<RunSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, mode, theme, started_at, ended_at, score, mistakes,
                    (SELECT COUNT(*) FROM puzzle_run_items i WHERE i.run_id = r.id)
             FROM puzzle_runs r WHERE mode = ?1 AND theme IS ?2 ORDER BY started_at DESC, id DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![mode, theme, limit], |r| {
            Ok(RunSummary { id: r.get(0)?, mode: r.get(1)?, theme: r.get(2)?, started_at: r.get(3)?, ended_at: r.get(4)?, score: r.get(5)?, mistakes: r.get(6)?, puzzles: r.get(7)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The catalogue puzzles any run has shown: not picked for a run again while others fit.
    pub fn run_seen(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT lichess_id FROM puzzle_run_items WHERE lichess_id IS NOT NULL")?;
        let ids = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, result: &str) -> RunItem {
        RunItem { lichess_id: Some(id.into()), puzzle_id: None, rating: Some(600), result: result.into(), ms: Some(4000) }
    }

    fn run(mode: &str, at: i64, score: u32, items: Vec<RunItem>) -> RunRecord {
        RunRecord { mode: mode.into(), theme: None, started_at: at, ended_at: at + 180_000, score, mistakes: 3, items }
    }

    #[test]
    fn runs_are_stored_with_their_puzzles_and_bests_per_mode() {
        let mut s = Store::open_in_memory().unwrap();
        assert_eq!(s.best_run("clock3", None).unwrap(), None);
        s.save_run(&run("clock3", 1_000, 12, vec![item("a", "solved"), item("b", "failed")])).unwrap();
        s.save_run(&run("clock3", 2_000, 17, vec![item("c", "solved")])).unwrap();
        s.save_run(&run("lives", 3_000, 30, vec![item("d", "failed")])).unwrap();
        assert_eq!(s.best_run("clock3", None).unwrap(), Some(17));
        assert_eq!(s.best_run("clock5", None).unwrap(), None);
        let recent = s.recent_runs("clock3", None, 10).unwrap();
        assert_eq!(recent.iter().map(|r| (r.score, r.puzzles)).collect::<Vec<_>>(), vec![(17, 1), (12, 2)], "newest first");
        assert_eq!(s.run_seen().unwrap(), ["a", "b", "c", "d"].into_iter().map(String::from).collect());
        // Runs do not touch your set, your attempts or your rating.
        assert_eq!(s.puzzle_count("lichess").unwrap(), 0);
        assert!(s.puzzle_rating().unwrap().is_none());
    }

    #[test]
    fn a_theme_set_needs_its_theme_and_results_are_checked() {
        let mut s = Store::open_in_memory().unwrap();
        let mut set = run("theme", 1_000, 7, vec![]);
        assert!(s.save_run(&set).is_err(), "a theme set without a theme");
        set.theme = Some("fork".into());
        s.save_run(&set).unwrap();
        assert_eq!(s.best_run("theme", Some("fork")).unwrap(), Some(7));
        assert_eq!(s.best_run("theme", Some("pin")).unwrap(), None);
        assert!(s.save_run(&run("lives", 1, 0, vec![item("x", "lost")])).is_err());
    }
}
