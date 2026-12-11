//! Per-account sync bookkeeping. The `state` column belongs to the platform adapter (its own
//! JSON); the store only keeps it next to the games it covers.

use luft_core::game::Source;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Result, Store, account_key};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SyncRecord {
    pub state: Option<String>,
    pub last_started_at: Option<i64>,
    pub last_finished_at: Option<i64>,
    pub last_error: Option<String>,
}

impl Store {
    pub fn sync_record(&self, source: Source, account: &str) -> Result<Option<SyncRecord>> {
        Ok(self
            .conn
            .query_row(
                "SELECT state, last_started_at, last_finished_at, last_error FROM sync_state
                 WHERE source = ?1 AND account = ?2",
                params![source.id(), account_key(account)],
                |r| {
                    Ok(SyncRecord {
                        state: r.get(0)?,
                        last_started_at: r.get(1)?,
                        last_finished_at: r.get(2)?,
                        last_error: r.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn sync_started(&mut self, source: Source, account: &str, now: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_state (source, account, last_started_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (source, account) DO UPDATE SET last_started_at = excluded.last_started_at",
            params![source.id(), account_key(account), now],
        )?;
        Ok(())
    }

    /// Records the end of a run. `error` is `None` for a complete run; a failed or cancelled
    /// run keeps the previous finish time, so the next automatic sync still happens.
    pub fn sync_finished(&mut self, source: Source, account: &str, now: i64, error: Option<&str>) -> Result<()> {
        match error {
            None => self.conn.execute(
                "UPDATE sync_state SET last_finished_at = ?3, last_error = NULL WHERE source = ?1 AND account = ?2",
                params![source.id(), account_key(account), now],
            )?,
            Some(error) => self.conn.execute(
                "UPDATE sync_state SET last_error = ?3 WHERE source = ?1 AND account = ?2",
                params![source.id(), account_key(account), error],
            )?,
        };
        Ok(())
    }
}
