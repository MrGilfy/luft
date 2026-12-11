//! Writing games.

use luft_core::game::{PreparedGame, Side, Source};
use rusqlite::{OptionalExtension, Transaction, params};

use crate::{Result, Store, account_key};

/// How a game reached the database. A game first imported from a file is replaced by the
/// platform's own version when the API delivers it (more metadata, linked account).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportedVia {
    Api,
    File,
}

impl ImportedVia {
    fn id(self) -> &'static str {
        match self {
            ImportedVia::Api => "api",
            ImportedVia::File => "file",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct InsertStats {
    pub added: u32,
    /// Already stored.
    pub duplicate: u32,
    /// Stored from a file before, now replaced by the platform's version.
    pub upgraded: u32,
}

impl InsertStats {
    pub fn add(&mut self, other: InsertStats) {
        self.added += other.added;
        self.duplicate += other.duplicate;
        self.upgraded += other.upgraded;
    }
}

/// The adapter's sync state, saved in the same transaction as the games it belongs to.
pub struct SyncUpdate<'a> {
    pub source: Source,
    pub account: &'a str,
    pub state: &'a str,
}

impl Store {
    /// Stores a batch of games in one transaction, together with the sync state that
    /// covers them (so a crash never records progress for games that were not saved).
    pub fn insert_games(
        &mut self,
        games: &[PreparedGame],
        via: ImportedVia,
        import_id: Option<i64>,
        now: i64,
        sync: Option<SyncUpdate<'_>>,
    ) -> Result<InsertStats> {
        let tx = self.conn.transaction()?;
        let mut stats = InsertStats::default();
        for game in games {
            insert_one(&tx, game, via, import_id, now, &mut stats)?;
        }
        if let Some(update) = sync {
            tx.execute(
                "INSERT INTO sync_state (source, account, state) VALUES (?1, ?2, ?3)
                 ON CONFLICT (source, account) DO UPDATE SET state = excluded.state",
                params![update.source.id(), account_key(update.account), update.state],
            )?;
        }
        tx.commit()?;
        Ok(stats)
    }

    /// Records a PGN import; returns its ID for [`Store::insert_games`].
    pub fn create_import(&mut self, file_names: &[String], now: i64) -> Result<i64> {
        let names = serde_json::to_string(file_names).map_err(|e| crate::StoreError::Corrupt(e.to_string()))?;
        self.conn.execute("INSERT INTO imports (file_names, imported_at) VALUES (?1, ?2)", params![names, now])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn finish_import(&mut self, id: i64, stats: InsertStats, skipped: u32) -> Result<()> {
        self.conn.execute(
            "UPDATE imports SET games_added = ?2, games_duplicate = ?3, games_skipped = ?4 WHERE id = ?1",
            params![id, stats.added + stats.upgraded, stats.duplicate, skipped],
        )?;
        Ok(())
    }

    /// chess.com reports only post-game ratings. Derives the pre-game ratings of one
    /// account's games, per rating pool (variant, time class, rated):
    /// - own side: the own post-game rating of the previous game in the pool (exact as long
    ///   as no game is missing); the first game of a pool uses its own value, flagged;
    /// - opponent: the own rating change mirrored (`after − own change`), always flagged;
    /// - casual games: ratings do not change, so before = after.
    ///
    /// Runs over the whole account, so games imported out of order correct themselves.
    pub fn derive_chesscom_ratings(&mut self, account: &str) -> Result<()> {
        self.conn.execute(
            "WITH seq AS (
                SELECT id, user_color, rated,
                    CASE user_color WHEN 'white' THEN white_rating_after ELSE black_rating_after END AS own_after,
                    CASE user_color WHEN 'white' THEN black_rating_after ELSE white_rating_after END AS opp_after,
                    LAG(CASE user_color WHEN 'white' THEN white_rating_after ELSE black_rating_after END)
                        OVER (PARTITION BY variant, time_class, rated ORDER BY ended_at, id) AS own_prev
                FROM games
                WHERE source = 'chesscom' AND account = ?1 AND user_color IS NOT NULL
            ),
            derived AS (
                SELECT id, user_color,
                    CASE WHEN rated = 0 THEN own_after ELSE COALESCE(own_prev, own_after) END AS own_before,
                    CASE WHEN rated = 0 THEN 0 ELSE own_prev IS NULL END AS own_est,
                    CASE WHEN rated = 0 THEN opp_after
                         ELSE opp_after + (own_after - COALESCE(own_prev, own_after)) END AS opp_before,
                    CASE WHEN rated = 0 THEN 0 ELSE 1 END AS opp_est
                FROM seq
            )
            UPDATE games SET
                white_rating_before = CASE derived.user_color WHEN 'white' THEN derived.own_before ELSE derived.opp_before END,
                white_rating_before_estimated = CASE derived.user_color WHEN 'white' THEN derived.own_est ELSE derived.opp_est END,
                black_rating_before = CASE derived.user_color WHEN 'black' THEN derived.own_before ELSE derived.opp_before END,
                black_rating_before_estimated = CASE derived.user_color WHEN 'black' THEN derived.own_est ELSE derived.opp_est END
            FROM derived WHERE games.id = derived.id",
            params![account_key(account)],
        )?;
        Ok(())
    }
}

fn insert_one(
    tx: &Transaction<'_>,
    prepared: &PreparedGame,
    via: ImportedVia,
    import_id: Option<i64>,
    now: i64,
    stats: &mut InsertStats,
) -> Result<()> {
    let g = &prepared.game;
    let existing: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, imported_via FROM games WHERE source = ?1 AND source_id = ?2",
            params![g.source.id(), g.source_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let color = g.user_color.map(Side::id);
    let account = g.account.as_deref().map(account_key);
    let opening = prepared.opening.as_ref();
    match existing {
        Some((id, old_via)) if old_via == "file" && via == ImportedVia::Api => {
            // Same game, same moves: replace the metadata with the platform's version.
            tx.execute(
                "UPDATE games SET account = ?2, imported_via = 'api', url = ?3, pgn = ?4, rated = ?5,
                    time_class = ?6, time_control = ?7, base_s = ?8, increment_s = ?9, days_per_turn = ?10,
                    white_rating_before = ?11, white_rating_after = ?12, white_rating_before_estimated = ?13,
                    black_rating_before = ?14, black_rating_after = ?15, black_rating_before_estimated = ?16,
                    user_color = COALESCE(?17, user_color), termination = ?18, source_eco = ?19, source_opening = ?20,
                    started_at = ?21, ended_at = ?22, source_accuracy_white = ?23, source_accuracy_black = ?24,
                    date_precision = ?25, played_at = COALESCE(?21, ?22, played_at)
                 WHERE id = ?1",
                params![
                    id,
                    account,
                    g.url,
                    g.pgn,
                    g.rated,
                    g.time_class.map(|c| c.id()),
                    g.time_control,
                    g.clock.base_s,
                    g.clock.increment_s,
                    g.clock.days_per_turn,
                    g.white.rating_before,
                    g.white.rating_after,
                    g.white.rating_before_estimated,
                    g.black.rating_before,
                    g.black.rating_after,
                    g.black.rating_before_estimated,
                    color,
                    g.termination.id(),
                    g.source_eco,
                    g.source_opening,
                    g.started_at,
                    g.ended_at,
                    g.source_accuracy_white,
                    g.source_accuracy_black,
                    g.date_precision.id(),
                ],
            )?;
            stats.upgraded += 1;
        }
        Some((id, _)) => {
            if via == ImportedVia::Api {
                // Platforms fill in accuracies later; keep the newest numbers.
                tx.execute(
                    "UPDATE games SET source_accuracy_white = COALESCE(?2, source_accuracy_white),
                        source_accuracy_black = COALESCE(?3, source_accuracy_black) WHERE id = ?1",
                    params![id, g.source_accuracy_white, g.source_accuracy_black],
                )?;
            }
            stats.duplicate += 1;
        }
        None => {
            tx.execute(
                "INSERT INTO games (source, source_id, account, imported_via, import_id, url, pgn, variant, initial_fen,
                    rated, time_class, time_control, base_s, increment_s, days_per_turn, white_name, black_name,
                    white_rating_before, white_rating_after, white_rating_before_estimated,
                    black_rating_before, black_rating_after, black_rating_before_estimated,
                    user_color, result, termination, eco, opening_name, opening_ply, source_eco, source_opening,
                    started_at, ended_at, played_at, ply_count, source_accuracy_white, source_accuracy_black, imported_at,
                    date_precision, vs_computer)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                    ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40)",
                params![
                    g.source.id(),
                    g.source_id,
                    account,
                    via.id(),
                    import_id,
                    g.url,
                    g.pgn,
                    g.variant.id(),
                    g.initial_fen,
                    g.rated,
                    g.time_class.map(|c| c.id()),
                    g.time_control,
                    g.clock.base_s,
                    g.clock.increment_s,
                    g.clock.days_per_turn,
                    g.white.name,
                    g.black.name,
                    g.white.rating_before,
                    g.white.rating_after,
                    g.white.rating_before_estimated,
                    g.black.rating_before,
                    g.black.rating_after,
                    g.black.rating_before_estimated,
                    color,
                    g.result.pgn(),
                    g.termination.id(),
                    opening.map(|o| o.eco.as_str()),
                    opening.map(|o| o.name.as_str()),
                    opening.map(|o| o.ply),
                    g.source_eco,
                    g.source_opening,
                    g.started_at,
                    g.ended_at,
                    g.started_at.or(g.ended_at).unwrap_or(now),
                    prepared.moves.len() as i64,
                    g.source_accuracy_white,
                    g.source_accuracy_black,
                    now,
                    // Without a date the import time stands in, which is exact.
                    if g.started_at.is_some() { g.date_precision.id() } else { "time" },
                    g.vs_computer,
                ],
            )?;
            let game_id = tx.last_insert_rowid();
            let mut stmt = tx.prepare_cached(
                "INSERT INTO game_moves (game_id, ply, san, uci, position_key, clock_ms, source_eval_cp, source_eval_mate)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (i, m) in prepared.moves.iter().enumerate() {
                stmt.execute(params![
                    game_id,
                    i as i64 + 1,
                    m.san,
                    m.uci,
                    // SQLite integers are signed; the bits are what matters.
                    m.position_key as i64,
                    m.clock_ms,
                    m.eval_cp,
                    m.eval_mate,
                ])?;
            }
            stats.added += 1;
        }
    }
    Ok(())
}
