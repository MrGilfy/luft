//! Background sync of the linked accounts.
//!
//! One worker thread at a time; accounts are synced one after the other (the shared HTTP
//! client never sends two requests at once anyway). The worker has its own database
//! connection; the UI reads through another one. Progress goes to the UI as the
//! `sync-status` event, new games as `games-changed`.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use luft_core::{
    Platform,
    adapter::{FetchError, Http, SyncEvent, SyncSink},
    game::{NewGame, Source},
    pgn,
    settings::AutoAnalyze,
};
use luft_store::{ImportedVia, Store, SyncUpdate};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// Automatic syncs (app start, newly linked account) skip accounts synced this recently.
const STALE_AFTER_MS: i64 = 60 * 60 * 1000;

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Not part of the current run (or no run yet).
    Idle,
    /// Queued behind the other account.
    Waiting,
    Running,
    /// Waiting out the platform's rate limit.
    Paused,
    Done,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    done: u32,
    total: u32,
    label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AccountStatus {
    platform: Platform,
    account: String,
    phase: Phase,
    step: Option<Step>,
    /// Games received in a stream so far (Lichess).
    received: u32,
    /// New games stored in this run.
    added: u32,
    skipped: u32,
    paused_seconds: Option<u32>,
    error: Option<FetchError>,
    last_finished_at: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SyncStatus {
    running: bool,
    accounts: Vec<AccountStatus>,
}

#[derive(Default)]
pub struct Sync {
    status: Mutex<SyncStatus>,
    running: AtomicBool,
    cancel: AtomicBool,
}

impl Sync {
    pub fn status(&self) -> SyncStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn cancel(&self) {
        if self.running.load(Ordering::SeqCst) {
            self.cancel.store(true, Ordering::SeqCst);
        }
    }

    fn update(&self, app: &AppHandle, f: impl FnOnce(&mut SyncStatus)) {
        let snapshot = match self.status.lock() {
            Ok(mut status) => {
                f(&mut status);
                status.clone()
            }
            Err(_) => return,
        };
        let _ = app.emit("sync-status", snapshot);
    }

    fn update_account(&self, app: &AppHandle, index: usize, f: impl FnOnce(&mut AccountStatus)) {
        self.update(app, |status| {
            if let Some(account) = status.accounts.get_mut(index) {
                f(account);
            }
        });
    }
}

/// Fills in the last finish times without starting anything (for the status bar at start).
pub fn refresh_idle(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.sync.running.load(Ordering::SeqCst) {
        return;
    }
    let accounts = linked_accounts(&state);
    let records: Vec<Option<i64>> = match state.store.lock() {
        Ok(guard) => match guard.as_ref() {
            Ok(store) => accounts
                .iter()
                .map(|(p, a)| store.sync_record(Source::from(*p), a).ok().flatten().and_then(|r| r.last_finished_at))
                .collect(),
            Err(_) => return,
        },
        Err(_) => return,
    };
    state.sync.update(app, |status| {
        status.accounts = accounts
            .into_iter()
            .zip(records)
            .map(|((platform, account), last)| idle(platform, account, last))
            .collect();
    });
}

fn idle(platform: Platform, account: String, last_finished_at: Option<i64>) -> AccountStatus {
    AccountStatus {
        platform,
        account,
        phase: Phase::Idle,
        step: None,
        received: 0,
        added: 0,
        skipped: 0,
        paused_seconds: None,
        error: None,
        last_finished_at,
    }
}

fn linked_accounts(state: &AppState) -> Vec<(Platform, String)> {
    let settings = state.settings.lock().map(|s| s.accounts.clone()).unwrap_or_default();
    Platform::ALL
        .into_iter()
        .filter_map(|p| settings.get(p).map(|name| (p, name.to_owned())))
        .collect()
}

/// Starts a sync of all linked accounts in the background. `only_stale`: skip accounts that
/// finished a sync within the last hour (automatic syncs). Returns `false` if one is running.
pub fn start(app: &AppHandle, only_stale: bool) -> bool {
    let state = app.state::<AppState>();
    if state.sync.running.swap(true, Ordering::SeqCst) {
        return false;
    }
    state.sync.cancel.store(false, Ordering::SeqCst);
    let accounts = linked_accounts(&state);
    state.sync.update(app, |status| {
        status.running = true;
        status.accounts = accounts
            .iter()
            .map(|(p, a)| AccountStatus { phase: Phase::Waiting, ..idle(*p, a.clone(), None) })
            .collect();
    });

    let app = app.clone();
    let http = state.http.clone();
    let db = state.paths.database_file();
    thread::spawn(move || {
        let state = app.state::<AppState>();
        match Store::open(&db) {
            Ok(mut store) => {
                for (index, (platform, account)) in accounts.into_iter().enumerate() {
                    run_account(&app, &state.sync, &mut store, http.clone(), index, platform, &account, only_stale);
                }
            }
            Err(err) => {
                eprintln!("[sync] could not open the database: {err}");
                state.sync.update(&app, |status| {
                    for a in &mut status.accounts {
                        a.phase = Phase::Failed;
                        a.error = Some(FetchError::Store(err.to_string()));
                    }
                });
            }
        }
        state.sync.running.store(false, Ordering::SeqCst);
        state.sync.update(&app, |status| status.running = false);
        // New games: queue them for the analysis.
        state.analysis.wake();
        let _ = app.emit("games-changed", ());
    });
    true
}

#[allow(clippy::too_many_arguments)]
fn run_account(
    app: &AppHandle,
    sync: &Sync,
    store: &mut Store,
    http: Arc<dyn Http>,
    index: usize,
    platform: Platform,
    account: &str,
    only_stale: bool,
) {
    let source = Source::from(platform);
    let record = store.sync_record(source, account).ok().flatten().unwrap_or_default();
    let started = now_ms();
    if only_stale && record.last_finished_at.is_some_and(|t| started - t < STALE_AFTER_MS) {
        sync.update_account(app, index, |a| {
            a.phase = Phase::Idle;
            a.last_finished_at = record.last_finished_at;
        });
        return;
    }
    if sync.cancel.load(Ordering::SeqCst) {
        sync.update_account(app, index, |a| a.phase = Phase::Cancelled);
        return;
    }
    sync.update_account(app, index, |a| {
        a.phase = Phase::Running;
        a.last_finished_at = record.last_finished_at;
    });
    let _ = store.sync_started(source, account, started);

    let adapter = luft_adapters::adapter(platform, http);
    let mut sink = AppSink { app, sync, store, index, source, account };
    let result = adapter.fetch_games(account, record.state.as_deref(), &mut sink);

    if source == Source::Chesscom
        && let Err(err) = store.derive_chesscom_ratings(account)
    {
        eprintln!("[sync:{}] could not derive ratings: {err}", platform.id());
    }
    let finished = now_ms();
    let (phase, error) = match result {
        Ok(()) => (Phase::Done, None),
        Err(FetchError::Cancelled) => (Phase::Cancelled, None),
        Err(err) => (Phase::Failed, Some(err)),
    };
    let note = match (&phase, &error) {
        (Phase::Done, _) => None,
        (_, Some(err)) => Some(err.to_string()),
        _ => Some("cancelled".to_owned()),
    };
    if let Err(err) = store.sync_finished(source, account, finished, note.as_deref()) {
        eprintln!("[sync:{}] could not record the result: {err}", platform.id());
    }
    if let Some(err) = &error {
        eprintln!("[sync:{}] {err}", platform.id());
    }
    sync.update_account(app, index, |a| {
        a.phase = phase;
        a.error = error;
        a.paused_seconds = None;
        if phase == Phase::Done {
            a.last_finished_at = Some(finished);
        }
    });
}

struct AppSink<'a> {
    app: &'a AppHandle,
    sync: &'a Sync,
    store: &'a mut Store,
    index: usize,
    source: Source,
    account: &'a str,
}

impl SyncSink for AppSink<'_> {
    fn store(&mut self, games: Vec<NewGame>, state: &str) -> Result<(), String> {
        let total = games.len();
        let prepared: Vec<_> = games
            .into_iter()
            .filter_map(|g| {
                let id = g.source_id.clone();
                pgn::prepare(g).map_err(|err| eprintln!("[sync] game {id} skipped: {err}")).ok()
            })
            .collect();
        let rejected = (total - prepared.len()) as u32;
        let now = now_ms();
        let stats = self
            .store
            .insert_games(
                &prepared,
                ImportedVia::Api,
                None,
                now,
                Some(SyncUpdate { source: self.source, account: self.account, state }),
            )
            .map_err(|e| e.to_string())?;
        let added = stats.added + stats.upgraded;
        self.sync.update_account(self.app, self.index, |a| {
            a.added += added;
            a.skipped += rejected;
        });
        if added > 0 {
            // New games of a sync are the background analysis's default work (newest 20).
            if let Err(err) = self.store.flag_new_games(now, AutoAnalyze::NEW_GAMES) {
                eprintln!("[sync] could not flag new games for analysis: {err}");
            }
            self.app.state::<AppState>().analysis.wake();
            let _ = self.app.emit("games-changed", ());
        }
        Ok(())
    }

    fn event(&mut self, event: SyncEvent) {
        self.sync.update_account(self.app, self.index, |a| match event {
            SyncEvent::Step { done, total, label } => a.step = Some(Step { done, total, label }),
            SyncEvent::Received { games } => a.received = games,
            SyncEvent::Paused { seconds } => {
                a.phase = Phase::Paused;
                a.paused_seconds = Some(seconds);
            }
            SyncEvent::Skipped { games } => a.skipped += games,
        });
    }

    fn cancelled(&self) -> bool {
        self.sync.cancel.load(Ordering::SeqCst)
    }

    fn wait(&mut self, duration: Duration) -> bool {
        let until = Instant::now() + duration;
        while Instant::now() < until {
            if self.cancelled() {
                return false;
            }
            thread::sleep(Duration::from_millis(200));
        }
        self.sync.update_account(self.app, self.index, |a| {
            a.phase = Phase::Running;
            a.paused_seconds = None;
        });
        !self.cancelled()
    }

    fn now_ms(&self) -> i64 {
        now_ms()
    }
}
