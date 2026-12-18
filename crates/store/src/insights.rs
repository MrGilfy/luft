//! Reading games for Insights and asking for their analysis.

use std::collections::HashMap;

use luft_core::{
    game::{Outcome, Side, Source, Termination, TimeClass},
    insights::{GameFacts, UserMove},
    review::{MoveClass, Phase},
};
use rusqlite::{OptionalExtension, params_from_iter};
use serde::Serialize;

use crate::{GameFilter, Result, Store, analysis::IS_CURRENT, query::where_clause};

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

    /// "Analyze the rest": the games of a filter without a current result go to the background
    /// analysis, whatever its setting. Returns how many were added.
    pub fn request_analysis(&mut self, filter: &GameFilter) -> Result<u32> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "UPDATE games SET auto_analyze = 2
             WHERE auto_analyze != 2 AND user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause}
               AND NOT EXISTS (SELECT 1 FROM analyses a, analysis_key k WHERE k.id = 1 AND a.game_id = games.id
                   AND a.engine_config_id = k.engine_config_id AND a.model_version = k.model_version
                   AND a.thresholds_hash = k.thresholds_hash AND a.status IN ('done', 'running'))"
        );
        Ok(self.conn.execute(&sql, params_from_iter(values))? as u32)
    }

    /// Half-moves of the filter's games without a current result, for the time "Analyze the
    /// rest" will take.
    pub fn unanalyzed_plies(&self, filter: &GameFilter) -> Result<u64> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "SELECT COALESCE(SUM(ply_count), 0) FROM games
             WHERE user_color IS NOT NULL AND user_outcome IS NOT NULL AND {clause}
               AND NOT EXISTS (SELECT 1 FROM analyses a, analysis_key k WHERE k.id = 1 AND a.game_id = games.id
                   AND a.engine_config_id = k.engine_config_id AND a.model_version = k.model_version
                   AND a.thresholds_hash = k.thresholds_hash AND a.status IN ('done', 'running'))"
        );
        Ok(self.conn.query_row(&sql, params_from_iter(values), |r| r.get::<_, i64>(0))?.max(0) as u64)
    }
}
