//! Reading games for Insights and asking for their analysis.

use std::collections::HashMap;

use luft_core::{
    game::{Outcome, Side, Source, Termination, TimeClass},
    insights::{GameFacts, UserMove},
    review::{MoveClass, Phase},
};
use rusqlite::{OptionalExtension, params_from_iter};
use serde::Serialize;

use crate::{
    GameFilter, Result, Store,
    analysis::{IN_SCOPE, IS_CURRENT, OUTDATED},
    query::where_clause,
};

/// SQL: game `g` has neither a current result (or one in the making) nor an earlier one that
/// "Update all" would renew: what "Analyze the rest" takes.
fn rest() -> String {
    format!(
        "(NOT {OUTDATED} AND NOT EXISTS (SELECT 1 FROM analyses a WHERE a.game_id = g.id AND a.engine_config_id = k.engine_config_id
            AND a.model_version = k.model_version AND a.thresholds_hash = k.thresholds_hash AND a.status IN ('done', 'running')))"
    )
}

/// Games whose only rating is an earlier one (another model or other settings).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct OutdatedGames {
    pub games: u32,
    /// Those the background analysis will take without being asked again.
    pub waiting: u32,
    /// Milliseconds to rate them all again, estimated from the speed so far.
    pub ms: Option<f64>,
}

/// What the user's games offer to filter by (independent of the filters in effect).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct InsightOptions {
    pub sources: Vec<Source>,
    pub time_classes: Vec<TimeClass>,
    /// Some games are against a computer.
    pub computers: bool,
}

impl Store {
    /// The games of a filter whose side is known, seen from the user's side, with their current
    /// analysis and the user's accuracy in it. `scan` stays empty: the caller fills it in.
    pub fn insight_games(&self, filter: &GameFilter) -> Result<Vec<GameFacts>> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "SELECT games.id, played_at, source, time_class, base_s, increment_s, user_color, user_outcome, termination, opening_name,
                CASE user_color WHEN 'white' THEN black_name ELSE white_name END,
                CASE user_color WHEN 'white' THEN white_rating_before ELSE black_rating_before END,
                CASE user_color WHEN 'white' THEN white_rating_after ELSE black_rating_after END,
                CASE user_color WHEN 'white' THEN black_rating_before ELSE white_rating_before END,
                vs_computer, pa.analysis_id, pa.accuracy
             FROM games
             LEFT JOIN analysis_key k ON k.id = 1
             LEFT JOIN player_analyses pa ON pa.color = user_color AND pa.analysis_id = (
                 SELECT a.id FROM analyses a WHERE a.game_id = games.id AND a.status = 'done' AND {IS_CURRENT}
                 ORDER BY a.id DESC LIMIT 1)
             WHERE user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause}
             ORDER BY played_at, games.id"
        );
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(params_from_iter(values), |r| {
            let source: String = r.get(2)?;
            let time_class: Option<String> = r.get(3)?;
            let color: String = r.get(6)?;
            let outcome: String = r.get(7)?;
            let termination: String = r.get(8)?;
            Ok((
                source,
                color,
                outcome,
                GameFacts {
                    id: r.get(0)?,
                    played_at: r.get(1)?,
                    source: Source::Pgn,
                    time_class: time_class.as_deref().and_then(TimeClass::from_id),
                    base_s: r.get(4)?,
                    increment_s: r.get(5)?,
                    color: Side::White,
                    outcome: Outcome::Draw,
                    termination: Termination::from_id(&termination),
                    opening: r.get(9)?,
                    opponent: r.get(10)?,
                    rating_before: r.get(11)?,
                    rating_after: r.get(12)?,
                    opponent_rating_before: r.get(13)?,
                    vs_computer: r.get(14)?,
                    analysis_id: r.get(15)?,
                    accuracy: r.get(16)?,
                    moves: Vec::new(),
                    scan: Default::default(),
                },
            ))
        })?;
        let mut games = Vec::new();
        for row in rows {
            let (source, color, outcome, mut g) = row?;
            let (Some(source), Some(color), Some(outcome)) = (Source::from_id(&source), Side::from_id(&color), Outcome::from_id(&outcome)) else {
                continue;
            };
            (g.source, g.color, g.outcome) = (source, color, outcome);
            games.push(g);
        }
        self.add_user_moves(filter, &mut games)?;
        Ok(games)
    }

    /// The user's own moves of these games (same filter), with the class, phase and expected
    /// points (before and after) of the current analysis. Games from a set-up position are left without moves (the
    /// side to move at ply 1 is not known from the ply alone).
    fn add_user_moves(&self, filter: &GameFilter, games: &mut [GameFacts]) -> Result<()> {
        let index: HashMap<i64, usize> = games.iter().enumerate().map(|(i, g)| (g.id, i)).collect();
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "WITH cur AS (
                 SELECT games.id AS game_id, user_color, (SELECT a.id FROM analyses a WHERE a.game_id = games.id AND a.status = 'done'
                     AND {IS_CURRENT} ORDER BY a.id DESC LIMIT 1) AS analysis_id
                 FROM games LEFT JOIN analysis_key k ON k.id = 1
                 WHERE user_color IS NOT NULL AND user_outcome IS NOT NULL AND initial_fen IS NULL AND {clause})
             SELECT gm.game_id, gm.ply, gm.clock_ms, ma.class, ma.phase, ma.ep_before, ma.ep_after
             FROM cur JOIN game_moves gm ON gm.game_id = cur.game_id AND (gm.ply % 2 = 1) = (cur.user_color = 'white')
             LEFT JOIN move_analyses ma ON ma.analysis_id = cur.analysis_id AND ma.ply = gm.ply
             ORDER BY gm.game_id, gm.ply"
        );
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(values))?;
        while let Some(r) = rows.next()? {
            let Some(&i) = index.get(&r.get::<_, i64>(0)?) else { continue };
            let class: Option<String> = r.get(3)?;
            let phase: Option<String> = r.get(4)?;
            games[i].moves.push(UserMove {
                ply: r.get(1)?,
                clock_ms: r.get(2)?,
                class: class.as_deref().and_then(MoveClass::from_id),
                phase: phase.as_deref().and_then(Phase::from_id),
                ep_before: r.get(5)?,
                ep_after: r.get(6)?,
            });
        }
        Ok(())
    }

    /// Sources, time classes and computer games among the games whose side is known.
    pub fn insight_options(&self) -> Result<InsightOptions> {
        self.filter_options(true)
    }

    /// Sources, time classes and computer games among the games, all of them or (`known_side`)
    /// those whose side is known: the filters offer only what there are games for.
    pub fn filter_options(&self, known_side: bool) -> Result<InsightOptions> {
        let mut options = InsightOptions::default();
        let known = if known_side { "user_color IS NOT NULL AND user_outcome IS NOT NULL" } else { "1" };
        let mut stmt = self.conn.prepare_cached(&format!("SELECT DISTINCT source, time_class FROM games WHERE {known}"))?;
        let pairs = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
        for pair in pairs {
            let (source, class) = pair?;
            if let Some(s) = Source::from_id(&source)
                && !options.sources.contains(&s)
            {
                options.sources.push(s);
            }
            if let Some(c) = class.as_deref().and_then(TimeClass::from_id)
                && !options.time_classes.contains(&c)
            {
                options.time_classes.push(c);
            }
        }
        options.sources.sort_by_key(|s| Source::ALL.iter().position(|x| x == s));
        options.time_classes.sort_by_key(|c| TimeClass::ALL.iter().position(|x| x == c));
        options.computers = self
            .conn
            .query_row(&format!("SELECT 1 FROM games WHERE vs_computer = 1 AND {known} LIMIT 1"), [], |_| Ok(()))
            .optional()?
            .is_some();
        Ok(options)
    }

    /// "Analyze the rest": the games of a filter never analyzed so far go to the background
    /// analysis, whatever its setting. Returns how many were added. Those with an earlier rating
    /// are [`Self::request_update`]'s.
    pub fn request_analysis(&mut self, filter: &GameFilter) -> Result<u32> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "UPDATE games SET auto_analyze = 2
             WHERE auto_analyze != 2 AND user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause}
               AND id IN (SELECT g.id FROM games g, analysis_key k WHERE k.id = 1 AND {})",
            rest()
        );
        Ok(self.conn.execute(&sql, params_from_iter(values))? as u32)
    }

    /// Half-moves of the filter's games never analyzed so far, for the time "Analyze the rest"
    /// will take, and whether the background analysis takes them all without being asked (again).
    pub fn unanalyzed(&self, filter: &GameFilter) -> Result<(u64, bool)> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "SELECT COALESCE(SUM(g.ply_count), 0), COALESCE(MIN({IN_SCOPE}), 1) FROM games g, analysis_key k
             WHERE k.id = 1 AND {} AND g.id IN (
                 SELECT id FROM games WHERE user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause})",
            rest()
        );
        Ok(self.conn.query_row(&sql, params_from_iter(values), |r| Ok((r.get::<_, i64>(0)?.max(0) as u64, r.get(1)?)))?)
    }

    /// "Update all": the games of a filter that only have an earlier rating are rated again in the
    /// background, whatever its setting, after new games. Returns how many were added.
    pub fn request_update(&mut self, filter: &GameFilter) -> Result<u32> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "UPDATE games SET auto_analyze = 4
             WHERE auto_analyze NOT IN (2, 4) AND user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause}
               AND id IN (SELECT g.id FROM games g, analysis_key k WHERE k.id = 1 AND {OUTDATED})"
        );
        Ok(self.conn.execute(&sql, params_from_iter(values))? as u32)
    }

    /// The filter's games that only have an earlier rating, and how long rating them again takes.
    pub fn outdated_games(&self, filter: &GameFilter) -> Result<OutdatedGames> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "SELECT COUNT(*), COALESCE(SUM(waits), 0), COALESCE(SUM(CASE WHEN again THEN plies ELSE 0 END), 0),
                 COALESCE(SUM(CASE WHEN again THEN 0 ELSE plies END), 0)
             FROM (SELECT g.ply_count AS plies, {IN_SCOPE} AS waits,
                       EXISTS (SELECT 1 FROM analyses b WHERE b.game_id = g.id AND b.engine_config_id = k.engine_config_id
                           AND b.status = 'done') AS again
                   FROM games g, analysis_key k
                   WHERE k.id = 1 AND {OUTDATED} AND g.id IN (
                       SELECT id FROM games WHERE user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause}))"
        );
        let (games, waiting, again, first): (u32, u32, i64, i64) =
            self.conn.query_row(&sql, params_from_iter(values), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        // A changed depth searches everything anew; without a measured speed there is no estimate.
        let time = |plies: i64, rate: Option<f64>| if plies == 0 { Some(0.0) } else { rate.map(|r| plies as f64 * r) };
        let ms = match (time(again, self.ms_per_ply_again()?), time(first, self.ms_per_ply()?)) {
            (Some(a), Some(b)) if games > 0 => Some(a + b),
            _ => None,
        };
        Ok(OutdatedGames { games, waiting, ms })
    }
}
