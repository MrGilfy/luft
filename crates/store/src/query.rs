//! Reading games for the game list.

use luft_core::game::{Outcome, Side, Source, TimeClass};
use rusqlite::{OptionalExtension, Row, params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use crate::{Result, Store};

/// Filters of the game list. Empty lists mean "no filter"; within a list any value matches.
/// Outcome and color filters only match games whose side is known.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GameFilter {
    pub sources: Vec<Source>,
    pub time_classes: Vec<TimeClass>,
    pub outcomes: Vec<Outcome>,
    pub colors: Vec<Side>,
    /// `true` rated, `false` casual. Games whose mode is unknown (some PGN files) match neither.
    pub rated: Vec<bool>,
    /// `played_at` range, UTC ms, inclusive.
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// Opponent name or opening name (substring), or an ECO code.
    pub query: Option<String>,
    /// `false` leaves games against a computer out, `true` keeps only those.
    pub computers: Option<bool>,
    /// Only these games (a selection from Insights); the other filters still apply.
    pub ids: Option<Vec<i64>>,
}

/// Position in the list for the next page (keyset paging: newest first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub played_at: i64,
    pub id: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlayerRow {
    pub name: String,
    pub rating_before: Option<i32>,
    pub rating_after: Option<i32>,
    pub rating_before_estimated: bool,
}

/// One line of the game list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GameRow {
    pub id: i64,
    pub source: String,
    pub url: Option<String>,
    pub variant: String,
    pub rated: Option<bool>,
    pub time_class: Option<String>,
    pub time_control: Option<String>,
    pub base_s: Option<u32>,
    pub increment_s: Option<u32>,
    pub days_per_turn: Option<u32>,
    pub white: PlayerRow,
    pub black: PlayerRow,
    pub user_color: Option<String>,
    pub outcome: Option<String>,
    pub result: String,
    pub termination: String,
    pub eco: Option<String>,
    pub opening_name: Option<String>,
    pub played_at: i64,
    /// How exact `played_at` is: `time`, `day`, `month` or `year`.
    pub date_precision: String,
    pub ply_count: u32,
    /// Status of the current analysis (`running`, `done`, `failed`), `outdated` when only results
    /// of other analysis settings exist, `queued` when the background analysis will take it,
    /// `None` otherwise.
    pub analysis: Option<String>,
    /// The user's accuracy from the newest finished analysis.
    pub user_accuracy: Option<f64>,
    /// One side is a computer.
    pub vs_computer: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GamePage {
    pub rows: Vec<GameRow>,
    /// `None` when this was the last page.
    pub next: Option<Cursor>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub total: u32,
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MoveRow {
    pub san: String,
    /// King-takes-rook castling in Chess960 games.
    pub uci: String,
    pub clock_ms: Option<u32>,
}

/// Everything the detail panel shows about one game.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GameDetail {
    pub game: GameRow,
    pub pgn: String,
    pub initial_fen: Option<String>,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub moves: Vec<MoveRow>,
}

const ROW_COLUMNS: &str = "id, source, url, variant, rated, time_class, time_control, base_s, increment_s, days_per_turn,
    white_name, white_rating_before, white_rating_after, white_rating_before_estimated,
    black_name, black_rating_before, black_rating_after, black_rating_before_estimated,
    user_color, user_outcome, result, termination, eco, opening_name, played_at, ply_count, date_precision,
    COALESCE(
        (SELECT CASE WHEN (k.id IS NULL OR (a.engine_config_id = k.engine_config_id AND a.model_version = k.model_version
                    AND a.thresholds_hash = k.thresholds_hash)) THEN a.status WHEN a.status = 'done' THEN 'outdated' END
         FROM analyses a LEFT JOIN analysis_key k ON k.id = 1 WHERE a.game_id = games.id AND a.status != 'cancelled'
         ORDER BY (k.id IS NULL OR (a.engine_config_id = k.engine_config_id AND a.model_version = k.model_version
                    AND a.thresholds_hash = k.thresholds_hash)) DESC, (a.status = 'done') DESC, a.id DESC LIMIT 1),
        (SELECT 'queued' FROM analysis_key k WHERE k.id = 1
            AND (k.auto = 'all' OR (k.auto = 'new' AND games.auto_analyze = 1) OR games.auto_analyze = 2))),
    (SELECT pa.accuracy FROM analyses a JOIN player_analyses pa ON pa.analysis_id = a.id AND pa.color = games.user_color
        WHERE a.game_id = games.id AND a.status = 'done' ORDER BY a.id DESC LIMIT 1),
    vs_computer";

fn read_row(r: &Row<'_>) -> rusqlite::Result<GameRow> {
    Ok(GameRow {
        id: r.get(0)?,
        source: r.get(1)?,
        url: r.get(2)?,
        variant: r.get(3)?,
        rated: r.get(4)?,
        time_class: r.get(5)?,
        time_control: r.get(6)?,
        base_s: r.get(7)?,
        increment_s: r.get(8)?,
        days_per_turn: r.get(9)?,
        white: PlayerRow {
            name: r.get(10)?,
            rating_before: r.get(11)?,
            rating_after: r.get(12)?,
            rating_before_estimated: r.get(13)?,
        },
        black: PlayerRow {
            name: r.get(14)?,
            rating_before: r.get(15)?,
            rating_after: r.get(16)?,
            rating_before_estimated: r.get(17)?,
        },
        user_color: r.get(18)?,
        outcome: r.get(19)?,
        result: r.get(20)?,
        termination: r.get(21)?,
        eco: r.get(22)?,
        opening_name: r.get(23)?,
        played_at: r.get(24)?,
        ply_count: r.get(25)?,
        date_precision: r.get(26)?,
        analysis: r.get(27)?,
        user_accuracy: r.get(28)?,
        vs_computer: r.get(29)?,
    })
}

/// `WHERE` clause and its parameters for a filter. Columns are those of `games` (unqualified,
/// except `games.id`), so the table must not be aliased.
pub(crate) fn where_clause(filter: &GameFilter) -> (String, Vec<Value>) {
    let mut parts: Vec<String> = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    let mut any_of = |column: &str, ids: Vec<&str>, values: &mut Vec<Value>| {
        if ids.is_empty() {
            return;
        }
        let marks = vec!["?"; ids.len()].join(", ");
        parts.push(format!("{column} IN ({marks})"));
        values.extend(ids.into_iter().map(|s| Value::Text(s.to_owned())));
    };
    any_of("source", filter.sources.iter().map(|s| s.id()).collect(), &mut values);
    any_of("time_class", filter.time_classes.iter().map(|c| c.id()).collect(), &mut values);
    any_of("user_outcome", filter.outcomes.iter().map(|o| o.id()).collect(), &mut values);
    any_of("user_color", filter.colors.iter().map(|c| c.id()).collect(), &mut values);
    if !filter.rated.is_empty() {
        let marks = vec!["?"; filter.rated.len()].join(", ");
        parts.push(format!("rated IN ({marks})"));
        values.extend(filter.rated.iter().map(|r| Value::Integer(i64::from(*r))));
    }
    if let Some(from) = filter.from {
        parts.push("played_at >= ?".into());
        values.push(Value::Integer(from));
    }
    if let Some(to) = filter.to {
        parts.push("played_at <= ?".into());
        values.push(Value::Integer(to));
    }
    if let Some(query) = filter.query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let escaped = query.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let like = format!("%{escaped}%");
        parts.push(
            "(CASE user_color WHEN 'white' THEN black_name WHEN 'black' THEN white_name
                ELSE white_name || char(31) || black_name END LIKE ? ESCAPE '\\'
              OR opening_name LIKE ? ESCAPE '\\' OR eco = ? COLLATE NOCASE)"
                .into(),
        );
        values.push(Value::Text(like.clone()));
        values.push(Value::Text(like));
        values.push(Value::Text(query.to_owned()));
    }
    if let Some(computers) = filter.computers {
        parts.push("vs_computer = ?".into());
        values.push(Value::Integer(i64::from(computers)));
    }
    if let Some(ids) = &filter.ids {
        if ids.is_empty() {
            parts.push("0".into());
        } else {
            let marks = vec!["?"; ids.len()].join(", ");
            parts.push(format!("games.id IN ({marks})"));
            values.extend(ids.iter().map(|id| Value::Integer(*id)));
        }
    }
    let clause = if parts.is_empty() { "1".to_owned() } else { parts.join(" AND ") };
    (clause, values)
}

/// The user's rating in one pool (a platform and a time control: different scales, never mixed),
/// for the rating line above the game list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RatingLine {
    pub source: String,
    pub time_class: String,
    /// Rated games in this pool with the user's rating.
    pub games: i64,
    /// Of the user's last 60 rated games (within the filter), how many are in this pool.
    pub recent: i64,
    /// The last 20: played at, the user's rating after the game, the outcome; oldest first.
    pub points: Vec<(i64, i32, Option<String>)>,
}

impl Store {
    /// Every rating pool with rated games, within the filter's platforms and time controls only
    /// (the other filters do not narrow a rating history). Played most lately first.
    pub fn rating_lines(&self, filter: &GameFilter) -> Result<Vec<RatingLine>> {
        let pools = GameFilter { sources: filter.sources.clone(), time_classes: filter.time_classes.clone(), ..GameFilter::default() };
        let (clause, values) = where_clause(&pools);
        let sql = format!(
            "SELECT source, time_class, played_at,
                CASE user_color WHEN 'white' THEN white_rating_after ELSE black_rating_after END AS own, user_outcome
             FROM games
             WHERE {clause} AND rated = 1 AND source != 'pgn' AND time_class IS NOT NULL AND user_color IS NOT NULL
                AND (CASE user_color WHEN 'white' THEN white_rating_after ELSE black_rating_after END) IS NOT NULL
             ORDER BY played_at DESC, id DESC"
        );
        let mut lines: Vec<RatingLine> = Vec::new();
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(values))?;
        let mut seen = 0usize;
        while let Some(r) = rows.next()? {
            let (source, time_class): (String, String) = (r.get(0)?, r.get(1)?);
            let point = (r.get::<_, i64>(2)?, r.get::<_, i32>(3)?, r.get::<_, Option<String>>(4)?);
            let i = match lines.iter().position(|l| l.source == source && l.time_class == time_class) {
                Some(i) => i,
                None => {
                    lines.push(RatingLine { source, time_class, games: 0, recent: 0, points: Vec::new() });
                    lines.len() - 1
                }
            };
            let line = &mut lines[i];
            line.games += 1;
            if seen < 60 {
                line.recent += 1;
            }
            if line.points.len() < 20 {
                line.points.push(point);
            }
            seen += 1;
        }
        for line in &mut lines {
            line.points.reverse();
        }
        lines.sort_by_key(|l| (std::cmp::Reverse(l.recent), std::cmp::Reverse(l.games)));
        Ok(lines)
    }

    /// One page of games, newest first.
    pub fn list_games(&self, filter: &GameFilter, after: Option<Cursor>, limit: u32) -> Result<GamePage> {
        let (mut clause, mut values) = where_clause(filter);
        if let Some(c) = after {
            clause.push_str(" AND (played_at < ? OR (played_at = ? AND id < ?))");
            values.extend([Value::Integer(c.played_at), Value::Integer(c.played_at), Value::Integer(c.id)]);
        }
        let limit = limit.clamp(1, 1000);
        values.push(Value::Integer(i64::from(limit) + 1));
        let sql = format!("SELECT {ROW_COLUMNS} FROM games WHERE {clause} ORDER BY played_at DESC, id DESC LIMIT ?");
        let mut rows: Vec<GameRow> = self
            .conn
            .prepare_cached(&sql)?
            .query_map(params_from_iter(values), read_row)?
            .collect::<rusqlite::Result<_>>()?;
        let next = if rows.len() > limit as usize {
            rows.truncate(limit as usize);
            rows.last().map(|r| Cursor { played_at: r.played_at, id: r.id })
        } else {
            None
        };
        Ok(GamePage { rows, next })
    }

    pub fn summary(&self, filter: &GameFilter) -> Result<Summary> {
        let (clause, values) = where_clause(filter);
        let sql = format!(
            "SELECT COUNT(*), COUNT(*) FILTER (WHERE user_outcome = 'win'), COUNT(*) FILTER (WHERE user_outcome = 'draw'),
                COUNT(*) FILTER (WHERE user_outcome = 'loss') FROM games WHERE {clause}"
        );
        Ok(self.conn.prepare_cached(&sql)?.query_row(params_from_iter(values), |r| {
            Ok(Summary { total: r.get(0)?, won: r.get(1)?, drawn: r.get(2)?, lost: r.get(3)? })
        })?)
    }

    pub fn game_detail(&self, id: i64) -> Result<Option<GameDetail>> {
        let sql = format!("SELECT {ROW_COLUMNS}, pgn, initial_fen, started_at, ended_at FROM games WHERE id = ?1");
        let Some((game, pgn, initial_fen, started_at, ended_at)) = self
            .conn
            .query_row(&sql, params![id], |r| Ok((read_row(r)?, r.get(30)?, r.get(31)?, r.get(32)?, r.get(33)?)))
            .optional()?
        else {
            return Ok(None);
        };
        let moves = self
            .conn
            .prepare_cached("SELECT san, uci, clock_ms FROM game_moves WHERE game_id = ?1 ORDER BY ply")?
            .query_map(params![id], |r| Ok(MoveRow { san: r.get(0)?, uci: r.get(1)?, clock_ms: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(GameDetail { game, pgn, initial_fen, started_at, ended_at, moves }))
    }

    /// A game by its database ID, platform URL or platform ID (e.g. `live/123`, `L07dBpjM`).
    pub fn find_game(&self, query: &str) -> Result<Option<i64>> {
        if let Ok(id) = query.parse::<i64>()
            && self.conn.query_row("SELECT 1 FROM games WHERE id = ?1", params![id], |_| Ok(())).optional()?.is_some()
        {
            return Ok(Some(id));
        }
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM games WHERE url = ?1 OR source_id = ?1 OR url LIKE ?2 ORDER BY id LIMIT 1",
                params![query, format!("%{}%", query.trim_end_matches('/'))],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Total number of stored games.
    pub fn count_games(&self) -> Result<u32> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))?)
    }
}
