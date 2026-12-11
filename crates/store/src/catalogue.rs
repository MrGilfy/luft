//! The Lichess puzzle catalogue: a file of its own next to the game database
//! (`lichess-puzzles.sqlite`), so migrations and their backups never copy it and it can be
//! removed and fetched again at any time. It is built from the CSV in one go and then only
//! read; an update builds a new file and swaps it in. Puzzles you are shown are copied into
//! the game database, where their attempts and repetition live.

use std::{collections::HashMap, io::Read, ops::ControlFlow, path::Path};

use luft_core::puzzle::lichess::{self, Catalogued, Row};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::{Result, StoreError};

const SCHEMA: &str = "
    CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
    -- Theme names by bit: bits 0..63 in themes_lo, 64..127 in themes_hi.
    CREATE TABLE themes (bit INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
    CREATE TABLE puzzles (
        id          TEXT    PRIMARY KEY,
        fen         TEXT    NOT NULL,   -- after the opponent's move
        last_move   TEXT    NOT NULL,   -- the opponent's move (UCI)
        solution    TEXT    NOT NULL,   -- UCI, space-separated
        white       INTEGER NOT NULL,   -- the solver plays White
        rating      INTEGER NOT NULL,
        deviation   INTEGER NOT NULL,
        popularity  INTEGER NOT NULL,
        plays       INTEGER NOT NULL,
        themes_lo   INTEGER NOT NULL,
        themes_hi   INTEGER NOT NULL,
        game        TEXT    NOT NULL    -- the game on lichess.org, without the host
    ) WITHOUT ROWID;
";

/// Rows per transaction while importing.
const BATCH: usize = 20_000;

/// Where the file came from, as the server described it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceFile {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub size: Option<u64>,
}

/// What the catalogue holds and what the last update check found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogueInfo {
    pub puzzles: u64,
    /// The file it was built from.
    pub source: SourceFile,
    pub imported_at: Option<i64>,
    /// The last update check, and the file the server offered then.
    pub checked_at: Option<i64>,
    pub remote: Option<SourceFile>,
}

impl CatalogueInfo {
    /// The server offers a different file than the one imported.
    pub fn update_available(&self) -> bool {
        self.remote.as_ref().is_some_and(|r| r.etag.is_some() && r.etag != self.source.etag)
    }
}

/// How far an import got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportStats {
    /// Rows read from the CSV.
    pub read: u64,
    /// Kept: well tested and valid.
    pub kept: u64,
    /// Not usable (broken FEN or moves).
    pub invalid: u64,
}

pub struct Catalogue {
    conn: Connection,
}

/// What to pick: around a rating, with the screen's filters.
#[derive(Clone, Debug, Default)]
pub struct Pick {
    /// Your rating plus the difficulty offset.
    pub target: i32,
    /// `win` / `hold`; empty for both.
    pub kinds: Vec<String>,
    /// The solver's colour; `None` for both.
    pub white: Option<bool>,
    /// `opening` / `middlegame` / `endgame`; empty for all.
    pub phases: Vec<String>,
    /// One theme id, if any.
    pub theme: Option<String>,
    /// A narrower first band than ±100 (runs: ±50), before the usual ones.
    pub first_band: Option<i32>,
}

/// Bands around the target, tried in turn until one has a puzzle.
const BANDS: [i32; 5] = [100, 200, 400, 800, 4000];

/// Themes that make a puzzle "hold" on our screen (see `lichess::kind_of`).
const HOLD_THEMES: [&str; 2] = ["defensiveMove", "equality"];

impl Catalogue {
    /// Opens the catalogue; `None` when there is none.
    pub fn open(path: &Path) -> Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        Ok(Some(Self { conn }))
    }

    fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    fn set_meta(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.conn.execute("INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value", params![key, v])?,
            None => self.conn.execute("DELETE FROM meta WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    pub fn info(&self) -> Result<CatalogueInfo> {
        let num = |s: Option<String>| s.and_then(|v| v.parse::<i64>().ok());
        let file = |prefix: &str| -> Result<SourceFile> {
            Ok(SourceFile {
                etag: self.meta(&format!("{prefix}etag"))?,
                last_modified: self.meta(&format!("{prefix}last_modified"))?,
                size: num(self.meta(&format!("{prefix}size"))?).map(|n| n as u64),
            })
        };
        let checked_at = num(self.meta("checked_at")?);
        Ok(CatalogueInfo {
            puzzles: num(self.meta("puzzles")?).unwrap_or(0) as u64,
            source: file("")?,
            imported_at: num(self.meta("imported_at")?),
            checked_at,
            remote: if checked_at.is_some() { Some(file("remote_")?) } else { None },
        })
    }

    fn masks(&self, names: &[&str]) -> Result<Option<(i64, i64)>> {
        let mut lo = 0u64;
        let mut hi = 0u64;
        let mut any = false;
        for name in names {
            if let Some(bit) = self.conn.query_row("SELECT bit FROM themes WHERE name = ?1", [name], |r| r.get::<_, u32>(0)).optional()? {
                any = true;
                if bit < 64 { lo |= 1 << bit } else { hi |= 1 << (bit - 64) }
            }
        }
        Ok(any.then_some((lo as i64, hi as i64)))
    }

    /// The theme ids the catalogue knows, for the theme filter.
    pub fn themes(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT name FROM themes ORDER BY name")?;
        let names = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(names)
    }

    /// A random puzzle near `pick.target` that passes the filters and is not `seen`: first
    /// within ±100, then wider. `seed` chooses where in the band to start.
    pub fn pick(&self, pick: &Pick, seen: &dyn Fn(&str) -> bool, seed: u64) -> Result<Option<Catalogued>> {
        let mut filter = String::new();
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        let any_of = |filter: &mut String, args: &mut Vec<rusqlite::types::Value>, (lo, hi): (i64, i64), negate: bool| {
            filter.push_str(if negate { " AND (themes_lo & ? = 0 AND themes_hi & ? = 0)" } else { " AND (themes_lo & ? != 0 OR themes_hi & ? != 0)" });
            args.push(lo.into());
            args.push(hi.into());
        };
        if let Some(theme) = &pick.theme {
            match self.masks(&[theme])? {
                Some(m) => any_of(&mut filter, &mut args, m, false),
                // A theme only our own puzzles have.
                None => return Ok(None),
            }
        }
        if !pick.phases.is_empty() {
            let names: Vec<&str> = pick.phases.iter().map(String::as_str).collect();
            if let Some(m) = self.masks(&names)? {
                any_of(&mut filter, &mut args, m, false);
            }
        }
        let hold = pick.kinds.iter().any(|k| k == "hold");
        let win = pick.kinds.iter().any(|k| k == "win");
        if hold != win {
            match (self.masks(&HOLD_THEMES)?, hold) {
                (Some(m), _) => any_of(&mut filter, &mut args, m, win),
                (None, true) => return Ok(None),
                (None, false) => {}
            }
        }
        if let Some(white) = pick.white {
            filter.push_str(" AND white = ?");
            args.push((white as i64).into());
        }
        let columns = "id, fen, last_move, solution, white, rating, deviation, popularity, plays, themes_lo, themes_hi, game";
        let bands: Vec<i32> = pick.first_band.into_iter().filter(|b| *b > 0 && *b < BANDS[0]).chain(BANDS).collect();
        for band in bands {
            let (lo, hi) = (pick.target - band, pick.target + band);
            let start = lo + (seed % (2 * band as u64 + 1)) as i32;
            // From the random start up, then the part of the band below it.
            for (range, order) in [("rating >= ? AND rating <= ?", "ASC"), ("rating >= ? AND rating < ?", "DESC")] {
                let (a, b) = if order == "ASC" { (start, hi) } else { (lo, start) };
                let sql = format!("SELECT {columns} FROM puzzles WHERE {range}{filter} ORDER BY rating {order} LIMIT 256");
                let mut stmt = self.conn.prepare_cached(&sql)?;
                let mut params: Vec<rusqlite::types::Value> = vec![a.into(), b.into()];
                params.extend(args.iter().cloned());
                let rows = stmt.query_map(rusqlite::params_from_iter(params), |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, bool>(4)?,
                        [r.get::<_, i32>(5)?, r.get(6)?, r.get(7)?, r.get(8)?],
                        (r.get::<_, i64>(9)?, r.get::<_, i64>(10)?),
                        r.get::<_, String>(11)?,
                    ))
                })?;
                for row in rows {
                    let (id, fen, last_move, solution, white, [rating, deviation, popularity, plays], masks, game) = row?;
                    if seen(&id) {
                        continue;
                    }
                    return Ok(Some(Catalogued {
                        id,
                        fen,
                        last_move,
                        solution: solution.split_whitespace().map(str::to_owned).collect(),
                        white,
                        rating,
                        deviation,
                        popularity,
                        plays: plays.max(0) as u32,
                        themes: self.names(masks)?,
                        game,
                    }));
                }
            }
        }
        Ok(None)
    }

    fn names(&self, (lo, hi): (i64, i64)) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare_cached("SELECT bit, name FROM themes ORDER BY bit")?;
        let all = stmt.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for row in all {
            let (bit, name) = row?;
            let set = if bit < 64 { (lo as u64) >> bit & 1 } else { (hi as u64) >> (bit - 64) & 1 };
            if set == 1 {
                out.push(name);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Notes an update check: when, and the file the server offers (its own when unchanged).
    pub fn record_check(&self, at: i64, remote: &SourceFile) -> Result<()> {
        self.set_meta("checked_at", Some(&at.to_string()))?;
        self.set_meta("remote_etag", remote.etag.as_deref())?;
        self.set_meta("remote_last_modified", remote.last_modified.as_deref())?;
        self.set_meta("remote_size", remote.size.map(|s| s.to_string()).as_deref())?;
        Ok(())
    }

    /// Builds a new catalogue at `path` from the CSV (`csv` already decompressed), keeping the
    /// well-tested puzzles. `on_progress` is called every few thousand rows; breaking stops
    /// the import and leaves no file. Returns `None` when stopped.
    pub fn build(
        path: &Path,
        csv: impl Read,
        source: &SourceFile,
        now: i64,
        on_progress: &mut dyn FnMut(&ImportStats) -> ControlFlow<()>,
    ) -> Result<Option<ImportStats>> {
        let _ = std::fs::remove_file(path);
        let result = Self::write(path, csv, source, now, on_progress);
        if !matches!(result, Ok(Some(_))) {
            let _ = std::fs::remove_file(path);
        }
        result
    }

    fn write(path: &Path, csv: impl Read, source: &SourceFile, now: i64, on_progress: &mut dyn FnMut(&ImportStats) -> ControlFlow<()>) -> Result<Option<ImportStats>> {
        let mut conn = Connection::open(path)?;
        // Built in one go and swapped in only when complete: no journal needed.
        conn.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
        conn.execute_batch(SCHEMA)?;
        let mut reader = csv::ReaderBuilder::new().has_headers(true).from_reader(csv);
        let headers = reader.headers().map_err(corrupt)?.clone();
        let col = |name: &str| headers.iter().position(|h| h == name).ok_or_else(|| StoreError::Corrupt(format!("the puzzle file has no column {name}")));
        let [id, fen, moves, rating, deviation, popularity, plays, themes, game] =
            ["PuzzleId", "FEN", "Moves", "Rating", "RatingDeviation", "Popularity", "NbPlays", "Themes", "GameUrl"].map(col);
        let (id, fen, moves, rating, deviation, popularity, plays, themes, game) = (id?, fen?, moves?, rating?, deviation?, popularity?, plays?, themes?, game?);

        let mut stats = ImportStats::default();
        let mut bits: HashMap<String, u32> = HashMap::new();
        let mut batch: Vec<Catalogued> = Vec::with_capacity(BATCH);
        let mut record = csv::StringRecord::new();
        let int = |r: &csv::StringRecord, i: usize| r.get(i).and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1);
        loop {
            let more = reader.read_record(&mut record).map_err(corrupt)?;
            if more {
                stats.read += 1;
                let row = Row {
                    id: record.get(id).unwrap_or(""),
                    fen: record.get(fen).unwrap_or(""),
                    moves: record.get(moves).unwrap_or(""),
                    rating: int(&record, rating) as i32,
                    deviation: int(&record, deviation) as i32,
                    popularity: int(&record, popularity) as i32,
                    plays: int(&record, plays).max(0) as u32,
                    themes: record.get(themes).unwrap_or(""),
                    game_url: record.get(game).unwrap_or(""),
                };
                if row.well_tested() {
                    match lichess::convert(&row) {
                        Ok(p) => batch.push(p),
                        Err(_) => stats.invalid += 1,
                    }
                }
            }
            if batch.len() >= BATCH || (!more && !batch.is_empty()) {
                stats.kept += insert(&mut conn, &batch, &mut bits)?;
                batch.clear();
            }
            if (stats.read % 10_000 == 0 || !more) && on_progress(&stats).is_break() {
                return Ok(None);
            }
            if !more {
                break;
            }
        }
        conn.execute_batch("CREATE INDEX puzzles_by_rating ON puzzles (rating);")?;
        let catalogue = Self { conn };
        catalogue.set_meta("format", Some("1"))?;
        catalogue.set_meta(
            "filter",
            Some(&format!("popularity>={} plays>={} deviation<={}", lichess::MIN_POPULARITY, lichess::MIN_PLAYS, lichess::MAX_DEVIATION)),
        )?;
        catalogue.set_meta("puzzles", Some(&stats.kept.to_string()))?;
        catalogue.set_meta("imported_at", Some(&now.to_string()))?;
        catalogue.set_meta("etag", source.etag.as_deref())?;
        catalogue.set_meta("last_modified", source.last_modified.as_deref())?;
        catalogue.set_meta("size", source.size.map(|s| s.to_string()).as_deref())?;
        // The file just imported is the one the server offers.
        catalogue.record_check(now, source)?;
        catalogue.conn.execute_batch("PRAGMA optimize;")?;
        Ok(Some(stats))
    }

    /// Puts a newly built catalogue in place of the old one (if any).
    pub fn install(built: &Path, path: &Path) -> Result<()> {
        std::fs::rename(built, path)?;
        Ok(())
    }

    /// Removes the catalogue (puzzles already shown stay in the game database).
    pub fn remove(path: &Path) -> Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

fn corrupt(e: csv::Error) -> StoreError {
    StoreError::Corrupt(format!("the puzzle file could not be read: {e}"))
}

/// Inserts a batch in one transaction; new theme names get the next free bit (at most 128).
fn insert(conn: &mut Connection, batch: &[Catalogued], bits: &mut HashMap<String, u32>) -> Result<u64> {
    let tx = conn.transaction()?;
    let mut kept = 0;
    {
        let mut theme = tx.prepare_cached("INSERT INTO themes (bit, name) VALUES (?1, ?2)")?;
        let mut stmt = tx.prepare_cached(
            "INSERT OR IGNORE INTO puzzles (id, fen, last_move, solution, white, rating, deviation, popularity, plays, themes_lo, themes_hi, game)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        for p in batch {
            let (mut lo, mut hi) = (0u64, 0u64);
            for t in &p.themes {
                let bit = match bits.get(t) {
                    Some(&b) => b,
                    None if bits.len() < 128 => {
                        let b = bits.len() as u32;
                        theme.execute(params![b, t])?;
                        bits.insert(t.clone(), b);
                        b
                    }
                    None => continue,
                };
                if bit < 64 { lo |= 1 << bit } else { hi |= 1 << (bit - 64) }
            }
            kept += stmt.execute(params![
                p.id,
                p.fen,
                p.last_move,
                p.solution.join(" "),
                p.white,
                p.rating,
                p.deviation,
                p.popularity,
                p.plays,
                lo as i64,
                hi as i64,
                p.game
            ])? as u64;
        }
    }
    tx.commit()?;
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags,DailyDate
00sHx,q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 17,e8d7 a2e6 d7d8 f7f8,1760,80,83,172,mate mateIn2 middlegame short,https://lichess.org/yyznGmXs/black#34,Italian_Game Italian_Game_Classical_Variation,
00sJ9,r3r1k1/p4ppp/2p2n2/1p6/3P1qb1/2NQR3/PPB2PbP/R5K1 b - - 0 19,f4h4 e3g3,1500,76,40,900,advantage short,https://lichess.org/game/aaaa/black#38,,
0000D,5rk1/1p3ppp/pq3b2/8/8/1P1Q1N2/P4PPP/3R2K1 w - - 2 27,d3d6 f8d8 d6d8 f6d8,1460,75,96,37953,advantage endgame short,https://lichess.org/game/F8M8OS71#53,,
00bad,5rk1/1p3ppp/pq3b2/8/8/1P1Q1N2/P4PPP/3R2K1 w - - 2 27,d3d6 a1a8,1460,75,96,37953,advantage,https://lichess.org/game/x#1,,
";

    #[test]
    fn builds_a_catalogue_of_well_tested_puzzles() {
        let dir = tempfile::tempdir().unwrap();
        let built = dir.path().join("new.sqlite");
        let path = dir.path().join("lichess-puzzles.sqlite");
        let source = SourceFile { etag: Some("\"e1\"".into()), last_modified: Some("Tue, 01 Dec 2026 20:55:29 GMT".into()), size: Some(311) };
        let mut calls = 0;
        let stats = Catalogue::build(&built, CSV.as_bytes(), &source, 1000, &mut |_| {
            calls += 1;
            ControlFlow::Continue(())
        })
        .unwrap()
        .unwrap();
        // 00sJ9: popularity 40 (left out); 00bad: an illegal move.
        assert_eq!(stats, ImportStats { read: 4, kept: 2, invalid: 1 });
        assert!(calls >= 1);
        Catalogue::install(&built, &path).unwrap();
        let c = Catalogue::open(&path).unwrap().unwrap();
        let info = c.info().unwrap();
        assert_eq!((info.puzzles, info.source.clone(), info.imported_at), (2, source.clone(), Some(1000)));
        assert!(!info.update_available());
        let (fen, mask): (String, i64) = c.conn.query_row("SELECT fen, themes_lo FROM puzzles WHERE id = '0000D'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(fen, "5rk1/1p3ppp/pq1Q1b2/8/8/1P3N2/P4PPP/3R2K1 b - - 3 27");
        let endgame: i64 = c.conn.query_row("SELECT bit FROM themes WHERE name = 'endgame'", [], |r| r.get(0)).unwrap();
        assert_ne!(mask & (1 << endgame), 0);
        // A newer file on the server.
        c.record_check(2000, &SourceFile { etag: Some("\"e2\"".into()), ..source }).unwrap();
        assert!(c.info().unwrap().update_available());
        // Picking: near the target, with filters, never a puzzle already seen.
        let near = c.pick(&Pick { target: 1450, ..Pick::default() }, &|_| false, 0).unwrap().unwrap();
        assert_eq!(near.id, "0000D");
        assert_eq!(near.themes, ["advantage", "endgame", "short"]);
        let other = c.pick(&Pick { target: 1450, ..Pick::default() }, &|id| id == "0000D", 0).unwrap().unwrap();
        assert_eq!(other.id, "00sHx");
        let theme = |t: &str| Pick { target: 1450, theme: Some(t.into()), ..Pick::default() };
        assert_eq!(c.pick(&theme("mate"), &|_| false, 7).unwrap().map(|p| p.id), Some("00sHx".into()));
        assert_eq!(c.pick(&theme("pinBreaks"), &|_| false, 7).unwrap(), None);
        let black = Pick { target: 1450, white: Some(false), ..Pick::default() };
        assert_eq!(c.pick(&black, &|_| false, 3).unwrap().map(|p| p.id), Some("0000D".into()));
        let hold = Pick { target: 1450, kinds: vec!["hold".into()], ..Pick::default() };
        assert_eq!(c.pick(&hold, &|_| false, 3).unwrap(), None);
        let opening = Pick { target: 1450, phases: vec!["opening".into(), "endgame".into()], ..Pick::default() };
        assert_eq!(c.pick(&opening, &|_| false, 3).unwrap().map(|p| p.id), Some("0000D".into()));
        // Runs: ±50 first, then the usual bands (1460 and 1760 are both 150 from 1610).
        let run = |target| Pick { target, first_band: Some(50), ..Pick::default() };
        assert_eq!(c.pick(&run(1730), &|_| false, 0).unwrap().map(|p| p.id), Some("00sHx".into()));
        assert!(c.pick(&run(1610), &|_| false, 0).unwrap().is_some(), "an empty band widens");
        Catalogue::remove(&path).unwrap();
        assert!(Catalogue::open(&path).unwrap().is_none());
    }

    /// The real file: `LUFT_LICHESS_ZST=/path/to/lichess_db_puzzle.csv.zst cargo test --release -p luft-store real_import -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_import() {
        let zst = std::path::PathBuf::from(std::env::var("LUFT_LICHESS_ZST").expect("LUFT_LICHESS_ZST"));
        let out = zst.with_extension("sqlite");
        let started = std::time::Instant::now();
        let csv = zstd::Decoder::new(std::fs::File::open(&zst).unwrap()).unwrap();
        let stats = Catalogue::build(&out, csv, &SourceFile::default(), 0, &mut |s| {
            if s.read % 500_000 == 0 {
                eprintln!("{} read, {} kept, {} s", s.read, s.kept, started.elapsed().as_secs());
            }
            ControlFlow::Continue(())
        })
        .unwrap()
        .unwrap();
        eprintln!("{stats:?} in {} s, {} MB", started.elapsed().as_secs(), std::fs::metadata(&out).unwrap().len() >> 20);
    }

    #[test]
    fn a_stopped_import_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let built = dir.path().join("new.sqlite");
        let stopped = Catalogue::build(&built, CSV.as_bytes(), &SourceFile::default(), 1, &mut |_| ControlFlow::Break(())).unwrap();
        assert!(stopped.is_none());
        assert!(!built.exists());
    }
}
