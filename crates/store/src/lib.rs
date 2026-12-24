//! SQLite storage: games, analysis results, puzzles, endgames and
//! openings.
//!
//! The schema lives in numbered SQL files under `migrations/`; `PRAGMA user_version` records
//! how many have been applied. A database from a newer app version is refused instead of
//! being changed.
//!
//! Several [`Store`]s may be open on the same file (the sync worker writes while the UI
//! reads); the database runs in WAL mode for that.

mod analysis;
mod catalogue;
mod coach;
mod insert;
mod insights;
mod learned;
mod puzzles;
mod endgames;
mod runs;
mod query;
mod sync;

use std::{path::Path, time::Duration};

use rusqlite::{Connection, OpenFlags};

pub use catalogue::{Catalogue, CatalogueInfo, ImportStats, Pick, SourceFile};
pub use analysis::{AnalysisKey, EngineConfig, StoredLines, StoredReview};
pub use coach::{CoachPast, SaidLines};
pub use insert::{ImportedVia, InsertStats, SyncUpdate};
pub use insights::{InsightOptions, OutdatedGames};
pub use learned::{LearnedAttempt, LearnedLine, NewLine};
pub use puzzles::{AttemptResult, GamePuzzle, PuzzleRow, PuzzleScan, RatingState, StoredPuzzle};
pub use endgames::{EndgameAttempt, EndgamePosition, EndgameProgress, ScanGame};
pub use runs::{RunItem, RunRecord, RunSummary};
pub use query::{Cursor, GameDetail, GameFilter, GamePage, GameRow, MoveRow, PlayerRow, RatingLine, Summary};
pub use sync::SyncRecord;

const MIGRATIONS: &[&str] =
    &[
        include_str!("../migrations/0001_initial.sql"),
        include_str!("../migrations/0002_date_precision.sql"),
        include_str!("../migrations/0003_vs_computer.sql"),
        include_str!("../migrations/0004_analysis_scope.sql"),
        include_str!("../migrations/0005_analysis_key.sql"),
        include_str!("../migrations/0006_puzzles.sql"),
        include_str!("../migrations/0007_puzzle_reason.sql"),
        include_str!("../migrations/0008_lichess_puzzles.sql"),
        include_str!("../migrations/0009_puzzle_results.sql"),
        include_str!("../migrations/0010_puzzle_runs.sql"),
        include_str!("../migrations/0011_endgames.sql"),
        include_str!("../migrations/0012_openings.sql"),
        include_str!("../migrations/0013_learned_lines.sql"),
        include_str!("../migrations/0014_coach_lines.sql"),
    ];

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("could not create the data directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("the database was written by a newer version of the app (schema {found}, this version knows {known})")]
    TooNew { found: u32, known: u32 },
    #[error("stored data is not valid: {0}")]
    Corrupt(String),
    #[error("could not back up the database before upgrading it, so it was left unchanged: {0}")]
    Backup(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// How long to wait for another connection to the same file.
const BUSY: Duration = Duration::from_secs(10);

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens (and creates or upgrades) the database file.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(BUSY)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let found: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if found > 0 && found < MIGRATIONS.len() as u32 {
            backup(&conn, path, found)?;
        }
        Self::init(conn)
    }

    /// A copy in memory, for tools that only read: the file is never changed and never raised to a
    /// newer schema, so the app that wrote it can still open it.
    pub fn open_copy(path: &Path) -> Result<Self> {
        let file = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        file.busy_timeout(BUSY)?;
        let mut conn = Connection::open_in_memory()?;
        rusqlite::backup::Backup::new(&file, &mut conn)?.run_to_completion(1000, Duration::from_millis(5), None)?;
        Self::init(conn)
    }

    /// A private in-memory database, for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(BUSY)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<u32> {
        Ok(self.conn.pragma_query_value(None, "user_version", |row| row.get(0))?)
    }
}

/// How many backups taken before migrations are kept next to the database.
pub const KEEP_BACKUPS: usize = 3;

/// Copies the database (a consistent snapshot, WAL included) next to it before a migration:
/// `<file>.backup-<unix ms>-v<schema>`. Keeps the newest [`KEEP_BACKUPS`]. Without a backup the
/// migration does not run.
fn backup(conn: &Connection, path: &Path, schema: u32) -> Result<()> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return Err(StoreError::Backup("no file name".into()));
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let prefix = format!("{name}.backup-");
    let target = dir.join(format!("{prefix}{now:013}-v{schema}"));
    copy_to(conn, &target, schema)?;
    let mut old: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix)))
        .collect();
    old.sort();
    let excess = old.len().saturating_sub(KEEP_BACKUPS);
    for p in &old[..excess] {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

/// Writes the copy and reads it back; one that is not whole does not stay.
fn copy_to(conn: &Connection, target: &Path, schema: u32) -> Result<()> {
    let failed = |e: String| StoreError::Backup(e);
    if target.exists() {
        return Err(failed(format!("{} is already there", target.display())));
    }
    let name = target.to_str().ok_or_else(|| failed("path is not UTF-8".into()))?;
    let written = conn.execute("VACUUM INTO ?1", [name]).and_then(|_| {
        let copy = Connection::open_with_flags(target, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let found: u32 = copy.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let check: String = copy.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        Ok(if found == schema { check } else { format!("schema {found} instead of {schema}") })
    });
    let problem = match written {
        Ok(check) if check == "ok" => return Ok(()),
        Ok(check) => check,
        Err(e) => e.to_string(),
    };
    let _ = std::fs::remove_file(target);
    Err(failed(problem))
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let known = MIGRATIONS.len() as u32;
    let found: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if found > known {
        return Err(StoreError::TooNew { found, known });
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        if i + 1 == 2 {
            repair_file_dates(&tx)?;
        }
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

/// Migration 2: games from PGN files got the import time when their date was incomplete
/// (`1858.??.??`). Reads the date tags again from the stored PGN.
fn repair_file_dates(tx: &rusqlite::Transaction<'_>) -> Result<()> {
    let rows: Vec<(i64, String)> = tx
        .prepare("SELECT id, pgn FROM games WHERE imported_via = 'file'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut update = tx.prepare(
        "UPDATE games SET started_at = ?2, played_at = ?2, date_precision = ?3 WHERE id = ?1",
    )?;
    for (id, pgn) in rows {
        let tag = |name: &str| luft_core::pgn::header(&pgn, name).map(str::to_owned);
        if let Some((start, precision)) = luft_core::pgn::start_of(tag) {
            update.execute(rusqlite::params![id, start, precision.id()])?;
        }
    }
    Ok(())
}

/// Account names are compared case-insensitively; stored in lower case.
fn account_key(account: &str) -> String {
    account.trim().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backups(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.contains(".backup-"))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn backs_up_before_migrating_and_keeps_three() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        // A new database: nothing to back up.
        drop(Store::open(&path).unwrap());
        assert!(backups(dir.path()).is_empty());
        // Unchanged schema: no backup either.
        drop(Store::open(&path).unwrap());
        assert!(backups(dir.path()).is_empty());

        // A database of an older schema (the first three migrations) with a game in it.
        for round in 0..5 {
            let old = dir.path().join(format!("old{round}.sqlite"));
            {
                let conn = Connection::open(&old).unwrap();
                for sql in &MIGRATIONS[..3] {
                    conn.execute_batch(sql).unwrap();
                }
                conn.pragma_update(None, "user_version", 3).unwrap();
            }
            std::fs::rename(&old, &path).unwrap();
            let store = Store::open(&path).unwrap();
            assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
            std::thread::sleep(Duration::from_millis(3));
        }
        let kept = backups(dir.path());
        assert_eq!(kept.len(), KEEP_BACKUPS, "{kept:?}");
        assert!(kept.iter().all(|n| n.ends_with("-v3")));
        // The backup is a readable database of the old schema.
        let conn = Connection::open(dir.path().join(&kept[0])).unwrap();
        let v: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
        assert_eq!(v, 3);
    }

    /// A database as the first `n` migrations left it, with one account in it that is only in
    /// the write-ahead log.
    fn old_database(path: &Path, n: usize) -> Connection {
        let conn = Connection::open(path).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        for sql in &MIGRATIONS[..n] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", n as u32).unwrap();
        conn.execute_batch("CREATE TABLE marker (text TEXT); INSERT INTO marker VALUES ('kept')").unwrap();
        conn
    }

    fn marker(conn: &Connection) -> String {
        conn.query_row("SELECT text FROM marker", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn backs_up_everything_before_every_kind_of_step() {
        for n in 1..MIGRATIONS.len() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("luft.sqlite");
            // Still open elsewhere, so nothing was written back into the main file yet.
            let other = old_database(&path, n);
            let store = Store::open(&path).unwrap();
            assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
            assert_eq!(marker(&store.conn), "kept");
            let kept = backups(dir.path());
            assert_eq!(kept.len(), 1, "schema {n}: {kept:?}");
            let copy = Connection::open(dir.path().join(&kept[0])).unwrap();
            assert_eq!(copy.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0)).unwrap(), n as u32);
            assert_eq!(marker(&copy), "kept");
            drop(other);
        }
    }

    #[test]
    fn a_backup_never_writes_over_another_and_a_bad_one_does_not_stay() {
        let dir = tempfile::tempdir().unwrap();
        let conn = old_database(&dir.path().join("luft.sqlite"), 3);
        let target = dir.path().join("copy");
        std::fs::write(&target, "something else").unwrap();
        assert!(matches!(copy_to(&conn, &target, 3), Err(StoreError::Backup(_))));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "something else");
        let target = dir.path().join("wrong");
        assert!(matches!(copy_to(&conn, &target, 4), Err(StoreError::Backup(_))));
        assert!(!target.exists());
        assert!(copy_to(&conn, &dir.path().join("missing").join("copy"), 3).is_err());
    }

    #[test]
    fn a_copy_for_reading_leaves_the_file_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        drop(old_database(&path, 13));
        let before = std::fs::read(&path).unwrap();
        let store = Store::open_copy(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(marker(&store.conn), "kept");
        store.conn.execute("DELETE FROM marker", []).unwrap();
        assert!(std::fs::read(&path).unwrap() == before);
        assert!(backups(dir.path()).is_empty());
        // Also while the app has it open, with what is only in the log.
        let app = Connection::open(&path).unwrap();
        app.execute("UPDATE marker SET text = 'new'", []).unwrap();
        assert_eq!(marker(&Store::open_copy(&path).unwrap().conn), "new");
        assert_eq!(app.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0)).unwrap(), 13);
        // No file: an error, and none is made.
        assert!(Store::open_copy(&dir.path().join("none.sqlite")).is_err());
        assert!(!dir.path().join("none.sqlite").exists());
    }

    #[test]
    fn migrates_an_empty_database() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
        let tables: Vec<String> = store
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        for table in [
            "analyses",
            "analysis_lines",
            "engine_configs",
            "game_moves",
            "games",
            "imports",
            "move_analyses",
            "player_analyses",
            "position_evals",
            "sync_state",
        ] {
            assert!(tables.iter().any(|t| t == table), "missing {table}");
        }
    }

    #[test]
    fn reopening_keeps_data_and_does_not_migrate_twice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/luft.sqlite");
        Store::open(&path).unwrap().conn.execute("INSERT INTO imports (file_names, imported_at) VALUES ('[]', 1)", []).unwrap();
        let store = Store::open(&path).unwrap();
        let n: i64 = store.conn.query_row("SELECT COUNT(*) FROM imports", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn migration_2_repairs_dates_of_file_games() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        // A database at schema 1 with a file game that got the import time.
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        tx.execute_batch(MIGRATIONS[0]).unwrap();
        tx.pragma_update(None, "user_version", 1).unwrap();
        tx.commit().unwrap();
        conn.execute(
            "INSERT INTO games (source, source_id, imported_via, pgn, variant, white_name, black_name, result,
                termination, played_at, ply_count, imported_at)
             VALUES ('pgn', 'x', 'file', ?1, 'standard', 'Morphy', 'Duke', '1-0', 'other', 999, 2, 999)",
            [r#"[Event "Paris"]
[Date "1858.??.??"]
[Result "1-0"]

1. e4 e5 1-0"#],
        )
        .unwrap();
        drop(conn);
        let store = Store::open(&path).unwrap();
        let (played, precision): (i64, String) = store
            .conn
            .query_row("SELECT played_at, date_precision FROM games", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(precision, "year");
        assert_eq!(played, luft_core::pgn::partial_date(Some("1858.01.01"), None).unwrap().0);
    }

    #[test]
    fn migration_10_adds_the_run_tables_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..9] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 9).unwrap();
        tx.commit().unwrap();
        conn.execute_batch(
            "INSERT INTO puzzles (id, source, fen, position_key, solution, kind, created_at) VALUES (2, 'game', 'f', 'k2', 'e2e4', 'win', 1);
             INSERT INTO puzzle_attempts (id, puzzle_id, at, result, seconds) VALUES (8, 2, 11, 'failed', NULL);",
        )
        .unwrap();
        let schema = |c: &Connection| -> Vec<String> {
            c.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'puzzle_run%' AND name NOT LIKE 'endgame_%' AND name NOT LIKE 'repertoire_%' AND name NOT LIKE 'explorer_%' AND name NOT LIKE 'learned_%' AND name NOT LIKE 'coach_%' ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap()
        };
        let before = schema(&conn);
        drop(conn);
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(schema(&store.conn), before, "the existing tables and indexes are unchanged");
        let attempts: i64 = store.conn.query_row("SELECT COUNT(*) FROM puzzle_attempts", [], |r| r.get(0)).unwrap();
        assert_eq!(attempts, 1);
        let backups = std::fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with("-v9")).count();
        assert_eq!(backups, 1, "backed up before migrating");
        let id = store
            .save_run(&RunRecord { mode: "lives".into(), theme: None, started_at: 1, ended_at: 2, score: 0, mistakes: 3, items: vec![] })
            .unwrap();
        assert!(id > 0);
    }

    #[test]
    fn migration_11_adds_the_endgame_tables_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..10] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 10).unwrap();
        tx.commit().unwrap();
        conn.execute_batch(
            "INSERT INTO puzzles (id, source, fen, position_key, solution, kind, created_at) VALUES (2, 'game', 'f', 'k2', 'e2e4', 'win', 1);
             INSERT INTO puzzle_attempts (id, puzzle_id, at, result, seconds) VALUES (8, 2, 11, 'failed', NULL);
             INSERT INTO puzzle_runs (id, mode, theme, started_at, ended_at, score, mistakes) VALUES (1, 'lives', NULL, 1, 2, 5, 3);",
        )
        .unwrap();
        let schema = |c: &Connection| -> Vec<String> {
            c.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'endgame_%' AND name NOT LIKE 'repertoire_%' AND name NOT LIKE 'explorer_%' AND name NOT LIKE 'learned_%' AND name NOT LIKE 'coach_%' ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap()
        };
        let before = schema(&conn);
        drop(conn);
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(schema(&store.conn), before, "the existing tables and indexes are unchanged");
        let rows: (i64, i64) = store
            .conn
            .query_row("SELECT (SELECT COUNT(*) FROM puzzle_attempts), (SELECT COUNT(*) FROM puzzle_runs)", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(rows, (1, 1));
        let backups = std::fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with("-v10")).count();
        assert_eq!(backups, 1, "backed up before migrating");
        let a = EndgameAttempt { drill: "mate-q-1".into(), result: "solved".into(), reason: "mate".into(), moves: 8, optimum: Some(7), seconds: None };
        assert_eq!(store.record_endgame_attempt(&a, 5).unwrap().solved, 1);
    }

    #[test]
    fn migration_12_adds_the_openings_tables_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..11] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 11).unwrap();
        tx.commit().unwrap();
        let schema = |c: &Connection| -> Vec<String> {
            c.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'repertoire_%' AND name NOT LIKE 'explorer_%' ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap()
        };
        let before = schema(&conn);
        let tx = conn.transaction().unwrap();
        tx.execute_batch(MIGRATIONS[11]).unwrap();
        tx.commit().unwrap();
        assert_eq!(schema(&conn), before, "the existing tables and indexes are unchanged");
    }

    #[test]
    fn migration_14_adds_the_coach_lines_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..13] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 13).unwrap();
        tx.commit().unwrap();
        let schema = |c: &Connection| -> Vec<String> {
            c.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'coach_%' ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap()
        };
        let before = schema(&conn);
        drop(conn);
        let store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(schema(&store.conn), before, "the existing tables and indexes are unchanged");
        let lines: i64 = store.conn.query_row("SELECT COUNT(*) FROM coach_lines", [], |r| r.get(0)).unwrap();
        assert_eq!(lines, 0);
        let backups = std::fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with("-v13")).count();
        assert_eq!(backups, 1, "backed up before migrating");
    }

    #[test]
    fn migration_13_drops_the_unused_tables_of_12_adds_the_learned_lines_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..12] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 12).unwrap();
        tx.commit().unwrap();
        conn.execute_batch(
            "INSERT INTO puzzles (id, source, fen, position_key, solution, kind, created_at) VALUES (2, 'game', 'f', 'k2', 'e2e4', 'win', 1);
             INSERT INTO puzzle_attempts (id, puzzle_id, at, result, seconds) VALUES (8, 2, 11, 'failed', NULL);
             INSERT INTO endgame_progress (drill, attempts, solved, step) VALUES ('mate-q-1', 2, 1, 1);",
        )
        .unwrap();
        let schema = |c: &Connection| -> Vec<String> {
            c.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'repertoire_%' AND name NOT LIKE 'explorer_%' AND name NOT LIKE 'learned_%' AND name NOT LIKE 'coach_%' ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap()
        };
        let before = schema(&conn);
        drop(conn);
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(schema(&store.conn), before, "the other tables and indexes are unchanged");
        let tables: Vec<String> = store
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND (name LIKE 'repertoire_%' OR name LIKE 'explorer_%' OR name LIKE 'learned_%') ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(tables, ["learned_attempts", "learned_lines", "learned_progress"]);
        let rows: (i64, i64) = store
            .conn
            .query_row("SELECT (SELECT COUNT(*) FROM puzzle_attempts), (SELECT attempts FROM endgame_progress)", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(rows, (1, 2));
        let backups = std::fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with("-v12")).count();
        assert_eq!(backups, 1, "backed up before migrating");
        let line = NewLine { side: "white".into(), moves: vec!["e2e4".into()], name: "King's Pawn Game".into(), eco: "B00".into(), opening: "f:King's Pawn Game".into() };
        assert_eq!(store.add_learned_line(&line, 5).unwrap().due_at, Some(5));
    }

    #[test]
    fn migration_9_keeps_attempts_and_takes_lichess_puzzles_out_of_the_schedule() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..8] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 8).unwrap();
        tx.commit().unwrap();
        conn.execute_batch(
            "INSERT INTO puzzles (id, source, external_id, fen, position_key, solution, kind, created_at)
                 VALUES (1, 'lichess', 'abcde', 'f', 'k1', 'e2e4', 'win', 1);
             INSERT INTO puzzles (id, source, fen, position_key, solution, kind, created_at)
                 VALUES (2, 'game', 'f', 'k2', 'e2e4', 'win', 1);
             INSERT INTO puzzle_attempts (id, puzzle_id, at, result, seconds) VALUES (7, 1, 10, 'hint', 5), (8, 2, 11, 'failed', NULL);
             INSERT INTO puzzle_progress (puzzle_id, step, due_at, last_at) VALUES (1, 1, 99, 10), (2, 1, 98, 11);",
        )
        .unwrap();
        drop(conn);
        let store = Store::open(&path).unwrap();
        let attempts: Vec<(i64, i64, String)> = store
            .conn
            .prepare("SELECT id, puzzle_id, result FROM puzzle_attempts ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(attempts, [(7, 1, "hint".to_string()), (8, 2, "failed".to_string())]);
        let progress: Vec<(i64, bool, Option<i64>)> = store
            .conn
            .prepare("SELECT puzzle_id, retired, due_at FROM puzzle_progress ORDER BY puzzle_id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(progress, [(1, true, None), (2, false, Some(98))]);
        store.conn.execute("INSERT INTO puzzle_attempts (puzzle_id, at, result) VALUES (2, 12, 'mistake')", []).unwrap();
        assert!(store.conn.execute("INSERT INTO puzzle_attempts (puzzle_id, at, result) VALUES (2, 13, 'other')", []).is_err());
        // Deleting a puzzle still deletes its attempts.
        store.conn.execute("DELETE FROM puzzles WHERE id = 2", []).unwrap();
        let left: i64 = store.conn.query_row("SELECT COUNT(*) FROM puzzle_attempts", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 1);
    }

    #[test]
    fn migration_3_marks_computer_games_and_unlimited_games() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let tx = conn.transaction().unwrap();
        tx.execute_batch(MIGRATIONS[0]).unwrap();
        tx.execute_batch(MIGRATIONS[1]).unwrap();
        tx.pragma_update(None, "user_version", 2).unwrap();
        tx.commit().unwrap();
        conn.execute(
            "INSERT INTO games (source, source_id, imported_via, pgn, variant, time_class, white_name, black_name, result,
                termination, played_at, ply_count, imported_at)
             VALUES ('lichess', 'ai1', 'api', '1. e4 1-0', 'standard', 'daily', 'Stockfish level 1', 'me', '0-1', 'resignation', 1, 1, 1)",
            [],
        )
        .unwrap();
        drop(conn);
        let store = Store::open(&path).unwrap();
        let (computer, class, tc): (bool, Option<String>, Option<String>) = store
            .conn
            .query_row("SELECT vs_computer, time_class, time_control FROM games", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        assert!(computer);
        assert_eq!(class, None);
        assert_eq!(tc.as_deref(), Some("unlimited"));
    }

    #[test]
    fn refuses_a_newer_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("luft.sqlite");
        drop(Store::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        drop(conn);
        assert!(matches!(Store::open(&path), Err(StoreError::TooNew { found: 99, .. })));
    }
}
