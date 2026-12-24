//! Analysis results: engine configurations, the shared position cache, the queue of
//! analyses and the stored reviews.

use luft_core::{
    game::Side,
    settings::AutoAnalyze,
    review::{Line, Review},
    uci::Score,
};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Result, Store};

/// What makes stored results comparable; a change means new analyses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineConfig {
    pub engine_name: String,
    pub engine_version: String,
    pub nodes: u64,
    pub multipv: u32,
    pub hash_mb: u32,
}

/// What makes a result current: engine configuration, model and class limits. Results of
/// another key are outdated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalysisKey {
    pub config: i64,
    pub model_version: u32,
    pub thresholds: String,
}

fn auto_id(auto: AutoAnalyze) -> &'static str {
    match auto {
        AutoAnalyze::Off => "off",
        AutoAnalyze::New => "new",
        AutoAnalyze::All => "all",
    }
}

/// SQL: analysis `a` has the settings in effect (`k`, the `analysis_key` row; no row yet: every
/// result counts as current).
pub(crate) const IS_CURRENT: &str = "(k.id IS NULL OR (a.engine_config_id = k.engine_config_id
    AND a.model_version = k.model_version AND a.thresholds_hash = k.thresholds_hash))";
/// SQL: game `g` has no current result (done, failed or running).
const NEEDS: &str = "NOT EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.engine_config_id = k.engine_config_id
    AND a.model_version = k.model_version AND a.thresholds_hash = k.thresholds_hash AND a.status IN ('done', 'failed', 'running'))";
const NEEDS_OR_RUNNING: &str = "NOT EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.engine_config_id = k.engine_config_id
    AND a.model_version = k.model_version AND a.thresholds_hash = k.thresholds_hash AND a.status IN ('done', 'failed'))";
/// SQL: game `g` belongs to the background scope. `auto_analyze`: 1 flagged by a sync ("new
/// games"), 2 asked for by the user ("Analyze the rest" in Insights; taken whatever the setting),
/// 3 rated by an earlier model and among the newest when a new one came (as "new games"), 4 the
/// user asked to rate it again ("Update all" in Insights; taken whatever the setting).
pub(crate) const IN_SCOPE: &str = "(k.auto = 'all' OR (k.auto = 'new' AND g.auto_analyze IN (1, 3)) OR g.auto_analyze IN (2, 4))";
/// SQL: game `g` was analyzed, but only with other settings or an earlier model. A game whose
/// new analysis failed is not among them: it is not tried again by itself.
pub(crate) const OUTDATED: &str = "(EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.status = 'done')
    AND NOT EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.engine_config_id = k.engine_config_id
    AND a.model_version = k.model_version AND a.thresholds_hash = k.thresholds_hash AND a.status IN ('done', 'failed')))";
/// The share of a first analysis's time that rating a game again takes (its positions are stored,
/// only the special moves are searched again); used until some games here have been measured.
const AGAIN_SHARE: f64 = 0.4;

/// Lines of one position as stored, with their origin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoredLines {
    pub lines: Vec<Line>,
    pub from_cache: bool,
}

/// A finished review as the UI reads it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StoredReview {
    pub analysis_id: i64,
    pub status: String,
    pub review: Option<Review>,
    /// Engine lines per position (0 = start), best first.
    pub lines: Vec<Vec<Line>>,
}

fn score_columns(score: Score) -> (Option<i32>, Option<i32>) {
    match score {
        Score::Cp(cp) => (Some(cp), None),
        Score::Mate(n) => (None, Some(n)),
    }
}

fn score_from(cp: Option<i32>, mate: Option<i32>) -> Score {
    match (cp, mate) {
        (_, Some(n)) => Score::Mate(n),
        (Some(cp), None) => Score::Cp(cp),
        (None, None) => Score::Cp(0),
    }
}

impl Store {
    /// The row of an engine configuration, created on first use.
    pub fn engine_config_id(&mut self, c: &EngineConfig) -> Result<i64> {
        self.conn.execute(
            "INSERT OR IGNORE INTO engine_configs (engine_name, engine_version, nodes, multipv, hash_mb)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![c.engine_name, c.engine_version, c.nodes as i64, c.multipv, c.hash_mb],
        )?;
        Ok(self.conn.query_row(
            "SELECT id FROM engine_configs WHERE engine_name = ?1 AND engine_version = ?2 AND nodes = ?3
                AND multipv = ?4 AND hash_mb = ?5",
            params![c.engine_name, c.engine_version, c.nodes as i64, c.multipv, c.hash_mb],
            |r| r.get(0),
        )?)
    }

    /// Cached lines of a position without relevant history (key: FEN without the fullmove
    /// number). Only used for the first occurrence of a position in a game.
    pub fn cached_lines(&self, config: i64, position: &str) -> Result<Option<Vec<Line>>> {
        let lines: Vec<Line> = self
            .conn
            .prepare_cached(
                "SELECT score_cp, score_mate, depth, pv_uci FROM position_evals
                 WHERE engine_config_id = ?1 AND position = ?2 ORDER BY multipv_rank",
            )?
            .query_map(params![config, position], |r| {
                let pv: String = r.get(3)?;
                Ok(Line {
                    score: score_from(r.get(0)?, r.get(1)?),
                    depth: r.get(2)?,
                    pv: pv.split_whitespace().map(str::to_owned).collect(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok((!lines.is_empty()).then_some(lines))
    }

    pub fn cache_lines(&mut self, config: i64, position: &str, lines: &[Line]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for (rank, line) in lines.iter().enumerate() {
            let (cp, mate) = score_columns(line.score);
            tx.execute(
                "INSERT OR REPLACE INTO position_evals (engine_config_id, position, multipv_rank, score_cp, score_mate, depth, pv_uci)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![config, position, rank as i64 + 1, cp, mate, line.depth, line.pv.join(" ")],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Records the analysis settings in effect: results of other settings are outdated from now
    /// on, and `auto` says which games the background analysis takes on its own. A newer model
    /// than the one recorded (an update of Luft) flags the newest games analyzed before, as many
    /// as a sync's, if new games are analyzed automatically; the others wait until they are opened
    /// or the user asks. The flags are stored, so a restart goes on where it stopped.
    pub fn set_analysis_key(&mut self, key: &AnalysisKey, auto: AutoAnalyze) -> Result<()> {
        let tx = self.conn.transaction()?;
        let before: Option<u32> = tx.query_row("SELECT model_version FROM analysis_key WHERE id = 1", [], |r| r.get(0)).optional()?;
        tx.execute(
            "INSERT INTO analysis_key (id, engine_config_id, model_version, thresholds_hash, auto) VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET engine_config_id = excluded.engine_config_id,
                 model_version = excluded.model_version, thresholds_hash = excluded.thresholds_hash, auto = excluded.auto",
            params![key.config, key.model_version, key.thresholds, auto_id(auto)],
        )?;
        if auto == AutoAnalyze::New && before.is_some_and(|b| b < key.model_version) {
            tx.execute(
                &format!(
                    "UPDATE games SET auto_analyze = 3 WHERE auto_analyze = 0 AND id IN (
                         SELECT g.id FROM games g, analysis_key k WHERE k.id = 1 AND {OUTDATED}
                         ORDER BY g.played_at DESC, g.id DESC LIMIT ?1)"
                ),
                params![AutoAnalyze::NEW_GAMES],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The next game to analyze: the preferred (open) game if it lacks a current result, else
    /// (unless `background` is false) the background scope's next game: requested and new games
    /// first, then (scope "all") never analyzed games, then outdated ones, newest first. Games
    /// only rated again never hold up new ones.
    pub fn next_to_analyse(&self, preferred: Option<i64>, background: bool) -> Result<Option<i64>> {
        if let Some(id) = preferred
            && self.needs_analysis(id)?
        {
            return Ok(Some(id));
        }
        if !background {
            return Ok(None);
        }
        Ok(self
            .conn
            .query_row(
                &format!(
                    "SELECT g.id FROM games g, analysis_key k WHERE k.id = 1 AND {NEEDS} AND {IN_SCOPE}
                     ORDER BY CASE g.auto_analyze WHEN 2 THEN 0 WHEN 1 THEN 1 ELSE 2 END,
                         EXISTS (SELECT 1 FROM analyses d WHERE d.game_id = g.id AND d.status = 'done') ASC,
                         g.played_at DESC, g.id DESC
                     LIMIT 1"
                ),
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Games waiting for the analysis: the background scope's (if `background`) and the
    /// preferred game, the one running included.
    pub fn analysis_backlog(&self, preferred: Option<i64>, background: bool) -> Result<u32> {
        Ok(self.conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM games g, analysis_key k WHERE k.id = 1 AND {NEEDS_OR_RUNNING}
                     AND (g.id = ?1 OR (?2 AND {IN_SCOPE}))"
            ),
            params![preferred.unwrap_or(-1), background],
            |r| r.get(0),
        )?)
    }

    /// Half-moves of the games in [`Self::analysis_backlog`], for the time left.
    pub fn analysis_backlog_plies(&self, preferred: Option<i64>, background: bool) -> Result<u64> {
        Ok(self.conn.query_row(
            &format!(
                "SELECT COALESCE(SUM(g.ply_count), 0) FROM games g, analysis_key k WHERE k.id = 1 AND {NEEDS_OR_RUNNING}
                     AND (g.id = ?1 OR (?2 AND {IN_SCOPE}))"
            ),
            params![preferred.unwrap_or(-1), background],
            |r| r.get::<_, i64>(0),
        )?
        .max(0) as u64)
    }

    /// Wall-clock milliseconds per half-move of a game analysed from scratch with the current
    /// engine settings: the last 50 first analyses of their game. Later analyses of a game
    /// (other thresholds, model) reuse its searched positions and are much faster, so they
    /// would make an estimate for new games far too low.
    pub fn ms_per_ply(&self) -> Result<Option<f64>> {
        Ok(self.conn.query_row(
            "SELECT SUM(finished_at - started_at) * 1.0 / NULLIF(SUM(plies), 0) FROM (
                 SELECT a.finished_at, a.started_at, g.ply_count AS plies
                 FROM analyses a JOIN games g ON g.id = a.game_id JOIN analysis_key k ON k.id = 1
                 WHERE a.status = 'done' AND a.engine_config_id = k.engine_config_id AND g.ply_count > 0
                   AND a.finished_at IS NOT NULL AND a.started_at IS NOT NULL
                   AND NOT EXISTS (SELECT 1 FROM analyses b WHERE b.game_id = a.game_id AND b.id < a.id
                       AND b.engine_config_id = a.engine_config_id)
                 ORDER BY a.id DESC LIMIT 50)",
            [],
            |r| r.get(0),
        )?)
    }

    /// The same for games rated again: their positions were searched before with this engine and
    /// depth. Until some have been measured, a share of [`Self::ms_per_ply`].
    pub fn ms_per_ply_again(&self) -> Result<Option<f64>> {
        let measured: Option<f64> = self.conn.query_row(
            "SELECT SUM(finished_at - started_at) * 1.0 / NULLIF(SUM(plies), 0) FROM (
                 SELECT a.finished_at, a.started_at, g.ply_count AS plies
                 FROM analyses a JOIN games g ON g.id = a.game_id JOIN analysis_key k ON k.id = 1
                 WHERE a.status = 'done' AND a.engine_config_id = k.engine_config_id AND a.model_version = k.model_version
                   AND a.thresholds_hash = k.thresholds_hash AND g.ply_count > 0
                   AND a.finished_at IS NOT NULL AND a.started_at IS NOT NULL
                   AND EXISTS (SELECT 1 FROM analyses b WHERE b.game_id = a.game_id AND b.id < a.id
                       AND b.engine_config_id = a.engine_config_id AND b.status = 'done')
                 ORDER BY a.finished_at DESC LIMIT 50)",
            [],
            |r| r.get(0),
        )?;
        Ok(match measured {
            Some(ms) => Some(ms),
            None => self.ms_per_ply()?.map(|ms| ms * AGAIN_SHARE),
        })
    }

    /// Whether a game was analyzed before with the engine and depth in effect: rating it again is
    /// much faster than a first analysis.
    pub fn analyzed_before(&self, game_id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM analyses a, analysis_key k WHERE k.id = 1 AND a.game_id = ?1
                 AND a.engine_config_id = k.engine_config_id AND a.status = 'done')",
            params![game_id],
            |r| r.get(0),
        )?)
    }

    /// Whether a game has no current result (done, failed or running) yet.
    pub fn needs_analysis(&self, game_id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            &format!("SELECT COUNT(*) FROM games g, analysis_key k WHERE k.id = 1 AND g.id = ?1 AND {NEEDS}"),
            params![game_id],
            |r| r.get::<_, i64>(0),
        )? > 0)
    }

    /// Starts the current analysis of a game; returns its ID.
    pub fn begin_analysis(&mut self, game_id: i64, now: i64) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO analyses (game_id, engine_config_id, model_version, thresholds_hash, status, queued_at, started_at)
             SELECT ?1, k.engine_config_id, k.model_version, k.thresholds_hash, 'running', ?2, ?2 FROM analysis_key k WHERE k.id = 1
             ON CONFLICT (game_id, engine_config_id, model_version, thresholds_hash)
             DO UPDATE SET status = 'running', started_at = ?2, finished_at = NULL, error = NULL",
            params![game_id, now],
        )?;
        Ok(self.conn.query_row(
            "SELECT a.id FROM analyses a, analysis_key k WHERE k.id = 1 AND a.game_id = ?1 AND a.engine_config_id = k.engine_config_id
                 AND a.model_version = k.model_version AND a.thresholds_hash = k.thresholds_hash",
            params![game_id],
            |r| r.get(0),
        )?)
    }

    pub fn set_analysis_status(&mut self, id: i64, status: &str, now: i64, error: Option<&str>) -> Result<()> {
        let column = if status == "running" { "started_at" } else { "finished_at" };
        self.conn.execute(
            &format!("UPDATE analyses SET status = ?2, {column} = ?3, error = ?4 WHERE id = ?1"),
            params![id, status, now, error],
        )?;
        if status == "failed" {
            self.conn.execute("UPDATE games SET auto_analyze = 0 WHERE id = (SELECT game_id FROM analyses WHERE id = ?1)", params![id])?;
        }
        Ok(())
    }

    /// Analyses left `running` by a crash or a quit count as cancelled (taken again later).
    pub fn reset_interrupted(&mut self) -> Result<usize> {
        Ok(self.conn.execute("UPDATE analyses SET status = 'cancelled' WHERE status = 'running'", [])?)
    }

    /// Flags the games a sync stored at `imported_at` for the background analysis, keeping at
    /// most the newest `limit` flagged games overall.
    pub fn flag_new_games(&mut self, imported_at: i64, limit: u32) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("UPDATE games SET auto_analyze = 1 WHERE imported_at = ?1 AND imported_via = 'api'", params![imported_at])?;
        tx.execute(
            "UPDATE games SET auto_analyze = 0 WHERE auto_analyze = 1 AND id NOT IN
                 (SELECT id FROM games WHERE auto_analyze = 1 ORDER BY played_at DESC, id DESC LIMIT ?1)",
            params![limit],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Drops the background queue of new and requested games ("Stop").
    pub fn clear_new_game_flags(&mut self) -> Result<()> {
        self.conn.execute("UPDATE games SET auto_analyze = 0 WHERE auto_analyze != 0", [])?;
        Ok(())
    }

    /// A game whose analysis failed is tried again (when the user opens it again).
    pub fn forget_failed(&mut self, game_id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM analyses WHERE game_id = ?1 AND status = 'failed'", params![game_id])?;
        Ok(())
    }

    /// Stores a finished review: the lines it used and its results, in one transaction.
    pub fn save_review(&mut self, analysis_id: i64, lines: &[StoredLines], review: &Review, now: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM analysis_lines WHERE analysis_id = ?1", params![analysis_id])?;
        tx.execute("DELETE FROM move_analyses WHERE analysis_id = ?1", params![analysis_id])?;
        tx.execute("DELETE FROM player_analyses WHERE analysis_id = ?1", params![analysis_id])?;
        {
            let mut insert = tx.prepare_cached(
                "INSERT INTO analysis_lines (analysis_id, ply, multipv_rank, score_cp, score_mate, depth, pv_uci, from_cache)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (ply, stored) in lines.iter().enumerate() {
                for (rank, line) in stored.lines.iter().enumerate() {
                    let (cp, mate) = score_columns(line.score);
                    insert.execute(params![
                        analysis_id,
                        ply as i64,
                        rank as i64 + 1,
                        cp,
                        mate,
                        line.depth,
                        line.pv.join(" "),
                        stored.from_cache
                    ])?;
                }
            }
            let mut insert = tx.prepare_cached(
                "INSERT INTO move_analyses (analysis_id, ply, color, best_uci, ep_before, ep_after, ep_loss, class,
                    is_only_move, is_key_moment, accuracy, phase)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for m in &review.moves {
                insert.execute(params![
                    analysis_id,
                    m.ply,
                    m.color.id(),
                    m.best_uci,
                    m.ep_before,
                    m.ep_after,
                    m.ep_loss,
                    m.class.id(),
                    m.is_only_move,
                    m.is_key_moment,
                    m.accuracy,
                    m.phase.id()
                ])?;
            }
            let mut insert = tx.prepare_cached(
                "INSERT INTO player_analyses (analysis_id, color, accuracy, accuracy_opening, accuracy_middlegame, accuracy_endgame)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for p in &review.players {
                insert.execute(params![
                    analysis_id,
                    p.color.id(),
                    p.accuracy,
                    p.accuracy_opening,
                    p.accuracy_middlegame,
                    p.accuracy_endgame
                ])?;
            }
        }
        tx.execute(
            "UPDATE analyses SET status = 'done', finished_at = ?2, error = NULL, middlegame_ply = ?3, endgame_ply = ?4 WHERE id = ?1",
            params![analysis_id, now, review.middlegame_ply, review.endgame_ply],
        )?;
        tx.execute("UPDATE games SET auto_analyze = 0 WHERE id = (SELECT game_id FROM analyses WHERE id = ?1)", params![analysis_id])?;
        tx.commit()?;
        Ok(())
    }

    /// The analysis of a game as the review shows it: the current one (its results if done),
    /// else `outdated` (without results) when only results of other settings exist.
    pub fn load_review(&self, game_id: i64) -> Result<Option<StoredReview>> {
        type Head = (i64, String, Option<u32>, Option<u32>, bool);
        let Some((analysis_id, status, middle, end, current)): Option<Head> = self
            .conn
            .query_row(
                &format!(
                    "SELECT a.id, a.status, a.middlegame_ply, a.endgame_ply, {IS_CURRENT} FROM analyses a
                     LEFT JOIN analysis_key k ON k.id = 1
                     WHERE a.game_id = ?1 AND a.status != 'cancelled'
                     ORDER BY {IS_CURRENT} DESC, (a.status = 'done') DESC, a.id DESC LIMIT 1"
                ),
                params![game_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
        else {
            return Ok(None);
        };
        if !current {
            return Ok((status == "done").then(|| StoredReview { analysis_id, status: "outdated".into(), review: None, lines: Vec::new() }));
        }
        if status != "done" {
            return Ok(Some(StoredReview { analysis_id, status, review: None, lines: Vec::new() }));
        }
        let mut lines: Vec<Vec<Line>> = Vec::new();
        {
            let mut stmt = self.conn.prepare_cached(
                "SELECT ply, score_cp, score_mate, depth, pv_uci FROM analysis_lines WHERE analysis_id = ?1 ORDER BY ply, multipv_rank",
            )?;
            let rows = stmt.query_map(params![analysis_id], |r| {
                let pv: String = r.get(4)?;
                Ok((
                    r.get::<_, i64>(0)? as usize,
                    Line { score: score_from(r.get(1)?, r.get(2)?), depth: r.get(3)?, pv: pv.split_whitespace().map(str::to_owned).collect() },
                ))
            })?;
            for row in rows {
                let (ply, line) = row?;
                if lines.len() <= ply {
                    lines.resize(ply + 1, Vec::new());
                }
                lines[ply].push(line);
            }
        }
        let moves = self
            .conn
            .prepare_cached(
                "SELECT ply, color, best_uci, ep_before, ep_after, ep_loss, class, is_only_move, is_key_moment, accuracy, phase
                 FROM move_analyses WHERE analysis_id = ?1 ORDER BY ply",
            )?
            .query_map(params![analysis_id], |r| {
                let color: String = r.get(1)?;
                let class: String = r.get(6)?;
                let phase: String = r.get(10)?;
                Ok(luft_core::review::MoveReview {
                    ply: r.get(0)?,
                    color: Side::from_id(&color).unwrap_or(Side::White),
                    best_uci: r.get(2)?,
                    ep_before: r.get(3)?,
                    ep_after: r.get(4)?,
                    ep_loss: r.get(5)?,
                    class: luft_core::review::MoveClass::from_id(&class).unwrap_or(luft_core::review::MoveClass::Good),
                    is_only_move: r.get(7)?,
                    is_key_moment: r.get(8)?,
                    accuracy: r.get(9)?,
                    phase: match phase.as_str() {
                        "middlegame" => luft_core::review::Phase::Middlegame,
                        "endgame" => luft_core::review::Phase::Endgame,
                        _ => luft_core::review::Phase::Opening,
                    },
                    contradicted: false,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let players = self
            .conn
            .prepare_cached(
                "SELECT color, accuracy, accuracy_opening, accuracy_middlegame, accuracy_endgame FROM player_analyses
                 WHERE analysis_id = ?1 ORDER BY color DESC",
            )?
            .query_map(params![analysis_id], |r| {
                let color: String = r.get(0)?;
                Ok(luft_core::review::PlayerReview {
                    color: Side::from_id(&color).unwrap_or(Side::White),
                    accuracy: r.get(1)?,
                    accuracy_opening: r.get(2)?,
                    accuracy_middlegame: r.get(3)?,
                    accuracy_endgame: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(StoredReview {
            analysis_id,
            status,
            review: Some(Review { moves, players, middlegame_ply: middle, endgame_ply: end }),
            lines,
        }))
    }
}
