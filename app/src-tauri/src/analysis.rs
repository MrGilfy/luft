//! Background analysis of games.
//!
//! One manager thread. It takes one game at a time: the game open in the review first (it
//! interrupts a background game), else the background scope's next game (setting "Analyze
//! automatically": off, the games of the latest sync, at most 20, or everything; after an update
//! with a new rating model also the newest 20 analyzed before, and all of them when the user asks
//! in Insights). It searches it
//! with a pool of low-priority engine processes and stores the review. Nothing is queued ahead:
//! after changed settings old results are only outdated and redone when their game is opened.
//! The user can pause or stop the background work; an opened game is still analyzed.
//! While the Play view is visible the pool is paused (docs/fair-play.md, rule 1: no engine
//! work next to a game in progress). Progress goes to the UI as `analysis-status`, finished
//! games as `games-changed` and `analysis-done`.
//!
//! With nothing left to analyse, the same thread builds puzzles from the analysed games,
//! one game at a time, newest first, under the same rules (background on, not paused or stopped,
//! Play not shown); an opened game that needs its analysis interrupts it. New puzzles go to the
//! UI as `puzzles-changed`.

use std::{
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use luft_analysis::{AnalysisError, GameToAnalyse, Pool, Settings, puzzles};
use luft_core::{
    engine,
    game::{Side, TimeClass},
    puzzle::{self, GENERATOR_VERSION},
    review::{Thresholds, ep_model::MODEL_VERSION},
    settings::AutoAnalyze,
};
use luft_store::{AnalysisKey, EngineConfig, GamePuzzle, PuzzleScan, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{state::AppState, sync::now_ms};

const HASH_MB: u32 = 64;

#[derive(Clone, Debug, Default, Serialize)]
pub struct AnalysisStatus {
    /// "idle", "running", "puzzles" (building puzzles), "paused", "no-engine", "error"
    pub state: String,
    pub game_id: Option<i64>,
    pub done: usize,
    pub total: usize,
    /// Games waiting (the running one included).
    pub queued: u32,
    /// The user paused the background work.
    pub held: bool,
    pub error: Option<String>,
    /// Time left for the whole queue (analyses, or the puzzle search), from the measured speed.
    pub remaining_s: Option<u64>,
}

/// The speed measured in this session, for the time left: the last games are what counts
/// (cache hits, game length and the machine's load are all in it).
#[derive(Default)]
struct Speed {
    /// Milliseconds and half-moves of the last finished analyses.
    analyses: std::collections::VecDeque<(u64, u64)>,
    /// Milliseconds of the last finished puzzle scans.
    scans: std::collections::VecDeque<u64>,
}

impl Speed {
    const KEEP: usize = 10;

    fn analysed(&mut self, ms: u64, plies: u64) {
        if self.analyses.len() == Self::KEEP {
            self.analyses.pop_front();
        }
        self.analyses.push_back((ms, plies));
    }

    fn scanned(&mut self, ms: u64) {
        if self.scans.len() == Self::KEEP {
            self.scans.pop_front();
        }
        self.scans.push_back(ms);
    }

    fn ms_per_ply(&self) -> Option<f64> {
        let (ms, plies) = self.analyses.iter().fold((0, 0), |(a, b), (m, p)| (a + m, b + p));
        (plies > 0).then(|| ms as f64 / plies as f64)
    }

    fn ms_per_scan(&self) -> Option<f64> {
        (!self.scans.is_empty()).then(|| self.scans.iter().sum::<u64>() as f64 / self.scans.len() as f64)
    }
}

/// The best line of one position of the game being analysed, as soon as it is known.
#[derive(Clone, Serialize)]
struct PositionEvent<'a> {
    game_id: i64,
    /// Position after this many half-moves (0 = start).
    ply: usize,
    line: Option<&'a luft_core::review::Line>,
}

#[derive(Default)]
pub struct Analysis {
    status: Mutex<AnalysisStatus>,
    /// The game open in the review, analysed first.
    preferred: Mutex<Option<i64>>,
    play_visible: AtomicBool,
    /// The opened game changed: a background game in progress gives way.
    preempt: AtomicBool,
    /// Background work paused by the user (until resumed).
    held: AtomicBool,
    /// Background work stopped by the user (until the setting changes or the app restarts).
    stopped: AtomicBool,
    /// A game opened again whose analysis failed: try it once more.
    retry_failed: Mutex<Option<i64>>,
    /// Something changed (new games, settings, preferred game): look again.
    wake: (Mutex<bool>, Condvar),
}

impl Analysis {
    pub fn status(&self) -> AnalysisStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn wake(&self) {
        let (lock, cvar) = &self.wake;
        if let Ok(mut flag) = lock.lock() {
            *flag = true;
            cvar.notify_all();
        }
    }

    pub fn prefer(&self, game_id: Option<i64>) {
        if let Ok(mut p) = self.preferred.lock() {
            *p = game_id;
        }
        if game_id.is_some() {
            self.preempt.store(true, Ordering::SeqCst);
            if let Ok(mut r) = self.retry_failed.lock() {
                *r = game_id;
            }
        }
        self.wake();
    }

    /// Pauses or resumes the background work (not the opened game).
    pub fn hold(&self, held: bool) {
        self.held.store(held, Ordering::SeqCst);
        if !held {
            self.stopped.store(false, Ordering::SeqCst);
        }
        self.wake();
    }

    /// Stops the background work: the new games' queue is dropped; with "Everything" the
    /// background rests until the setting changes or the app restarts.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.held.store(false, Ordering::SeqCst);
        self.wake();
    }

    fn preferred(&self) -> Option<i64> {
        self.preferred.lock().ok().and_then(|p| *p)
    }

    /// Play is on screen: background work that could disturb a game waits.
    pub fn play_visible(&self) -> bool {
        self.play_visible.load(Ordering::SeqCst)
    }

    pub fn set_play_visible(&self, visible: bool) {
        self.play_visible.store(visible, Ordering::SeqCst);
        self.wake();
    }

    fn wait(&self, timeout: Duration) {
        let (lock, cvar) = &self.wake;
        if let Ok(flag) = lock.lock() {
            let (mut flag, _) = cvar.wait_timeout_while(flag, timeout, |woken| !*woken).unwrap_or_else(|e| e.into_inner());
            *flag = false;
        }
    }

    fn update(&self, app: &AppHandle, f: impl FnOnce(&mut AnalysisStatus)) {
        let snapshot = match self.status.lock() {
            Ok(mut s) => {
                f(&mut s);
                s.clone()
            }
            Err(_) => return,
        };
        let _ = app.emit("analysis-status", snapshot);
    }
}

/// Starts the manager thread (once, at app start).
pub fn start(app: AppHandle) {
    // Until the UI reports its first screen, Play counts as shown: no engine starts next to a
    // play page that is still loading (the UI reports a screen without Play at once).
    app.state::<AppState>().analysis.play_visible.store(true, Ordering::SeqCst);
    thread::spawn(move || run(app));
}

fn run(app: AppHandle) {
    let state = app.state::<AppState>();
    let analysis = &state.analysis;
    let mut store = match Store::open(&state.paths.database_file()) {
        Ok(s) => s,
        Err(err) => {
            analysis.update(&app, |s| {
                s.state = "error".into();
                s.error = Some(err.to_string());
            });
            return;
        }
    };
    let _ = store.reset_interrupted();
    let mut pool: Option<(Pool, u32)> = None;
    let mut last_key: Option<(AnalysisKey, AutoAnalyze)> = None;
    let mut speed = Speed::default();

    loop {
        // The engine and the number of processes come from the settings; changes apply between
        // games.
        let (path, processes, settings, auto, puzzle_nodes) = {
            let s = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
            let limits = s.analysis.limits;
            let settings = Settings {
                nodes: s.analysis.depth.nodes(),
                thresholds: Thresholds {
                    excellent: limits.excellent,
                    good: limits.good,
                    inaccuracy: limits.inaccuracy,
                    mistake: limits.mistake,
                },
                ..Settings::default()
            };
            (s.engine.path.clone().or_else(engine::find), s.analysis.processes, settings, s.analysis.auto, s.analysis.puzzle_nodes)
        };
        let Some(path) = path else {
            analysis.update(&app, |s| s.state = "no-engine".into());
            analysis.wait(Duration::from_secs(30));
            continue;
        };
        if pool.as_ref().is_none_or(|(_, n)| *n != processes) {
            pool = None;
            match Pool::start(path, processes, HASH_MB) {
                Ok(p) => pool = Some((p, processes)),
                Err(err) => {
                    analysis.update(&app, |s| {
                        s.state = "error".into();
                        s.error = Some(err);
                    });
                    analysis.wait(Duration::from_secs(30));
                    continue;
                }
            }
        }
        let Some((pool_ref, _)) = pool.as_ref() else {
            analysis.wait(Duration::from_secs(30));
            continue;
        };
        // The configuration (and with it the cache and the queue) follows the depth setting.
        let config = match store.engine_config_id(&EngineConfig {
            engine_name: pool_ref.engine_name.clone(),
            engine_version: pool_ref.engine_name.clone(),
            nodes: settings.nodes,
            multipv: settings.multipv,
            hash_mb: HASH_MB,
        }) {
            Ok(id) => id,
            Err(err) => {
                eprintln!("[analysis] {err}");
                analysis.wait(Duration::from_secs(30));
                continue;
            }
        };
        let config = &config;

        // Record the settings in effect: results of other settings become outdated (the game
        // list shows that), nothing is queued for them.
        let key = AnalysisKey { config: *config, model_version: MODEL_VERSION, thresholds: settings.thresholds.key() };
        if last_key.as_ref() != Some(&(key.clone(), auto)) {
            if last_key.as_ref().is_some_and(|(_, a)| *a != auto) {
                analysis.stopped.store(false, Ordering::SeqCst);
            }
            if let Err(err) = store.set_analysis_key(&key, auto) {
                eprintln!("[analysis] {err}");
            }
            last_key = Some((key, auto));
            let _ = app.emit("games-changed", ());
        }
        if analysis.stopped.load(Ordering::SeqCst) {
            let _ = store.clear_new_game_flags();
        }
        if let Some(id) = analysis.retry_failed.lock().ok().and_then(|mut r| r.take()) {
            let _ = store.forget_failed(id);
        }
        analysis.preempt.store(false, Ordering::SeqCst);
        let preferred = analysis.preferred();
        let stopped = analysis.stopped.load(Ordering::SeqCst);
        let held = analysis.held.load(Ordering::SeqCst);
        let next = store.next_to_analyse(preferred, !held && !stopped).ok().flatten();
        let queued = store.analysis_backlog(preferred, !stopped).unwrap_or(0);
        let Some(game_id) = next else {
            let background = auto != AutoAnalyze::Off && !held && !stopped;
            if background && let Ok(Some(id)) = store.next_puzzle_scan(GENERATOR_VERSION, puzzle_nodes) {
                // Play shown: the puzzle search waits, and says so (it resumes when Play is left).
                if analysis.play_visible.load(Ordering::SeqCst) {
                    let queued = store.puzzle_scan_backlog(GENERATOR_VERSION, puzzle_nodes).unwrap_or(0);
                    analysis.update(&app, |s| *s = AnalysisStatus { state: "paused".into(), queued, ..AnalysisStatus::default() });
                    analysis.wait(Duration::from_secs(60));
                    continue;
                }
                if let Err(AnalysisError::Engine(_)) = scan_puzzles(&app, analysis, &mut store, pool_ref, id, puzzle_nodes, &mut speed) {
                    pool = None;
                }
                continue;
            }
            analysis.update(&app, |s| *s = AnalysisStatus { state: "idle".into(), queued, held, ..AnalysisStatus::default() });
            analysis.wait(Duration::from_secs(60));
            continue;
        };
        if analysis.play_visible.load(Ordering::SeqCst) {
            analysis.update(&app, |s| {
                s.state = "paused".into();
                s.queued = queued;
                s.held = held;
            });
            analysis.wait(Duration::from_secs(60));
            continue;
        }

        let analysis_id = match store.begin_analysis(game_id, now_ms()) {
            Ok(id) => id,
            Err(err) => {
                eprintln!("[analysis] game {game_id}: {err}");
                analysis.wait(Duration::from_secs(30));
                continue;
            }
        };
        let Some(game) = load_game(&store, game_id) else {
            let _ = store.set_analysis_status(analysis_id, "failed", now_ms(), Some("game not found"));
            continue;
        };
        // Time left: the half-moves still waiting at the speed of the last games here (before
        // the first one, that of earlier analyses with these settings, first ones or repeated
        // ones like this game's).
        let backlog_plies = store.analysis_backlog_plies(preferred, !stopped).unwrap_or(0) as f64;
        let game_plies = game.moves.len() as f64;
        let rate = speed.ms_per_ply().or_else(|| {
            let again = store.analyzed_before(game_id).unwrap_or(false);
            if again { store.ms_per_ply_again() } else { store.ms_per_ply() }.ok().flatten()
        });
        let remaining = |done: usize, total: usize| {
            let left = backlog_plies - if total > 0 { game_plies * done as f64 / total as f64 } else { 0.0 };
            rate.map(|r| (left.max(0.0) * r / 1000.0).round() as u64)
        };
        analysis.update(&app, |s| {
            *s = AnalysisStatus { state: "running".into(), game_id: Some(game_id), queued, held, remaining_s: remaining(0, 0), ..AnalysisStatus::default() };
        });
        let started = std::time::Instant::now();
        let _ = app.emit("games-changed", ());

        // Pause and resume follow the Play view: the analysis polls this about every 200 ms. A
        // background game gives way (cancelled, its positions stay cached) when the user opens
        // another game, pauses or stops.
        let play = &analysis.play_visible;
        let was_paused = AtomicBool::new(false);
        let is_preferred = preferred == Some(game_id);
        let follow_play = || {
            let paused = play.load(Ordering::SeqCst);
            pool_ref.pause(paused);
            if was_paused.swap(paused, Ordering::SeqCst) != paused {
                analysis.update(&app, |s| s.state = if paused { "paused".into() } else { "running".into() });
            }
            if is_preferred {
                return false;
            }
            let opened = analysis.preempt.load(Ordering::SeqCst) && analysis.preferred().is_some_and(|p| p != game_id);
            opened || analysis.held.load(Ordering::SeqCst) || analysis.stopped.load(Ordering::SeqCst)
        };
        follow_play();
        let mut on_progress = |step: luft_analysis::Step<'_>| {
            if let Some((ply, lines)) = step.position {
                // The review of this game draws its evaluation graph while it fills in.
                let _ = app.emit("analysis-position", PositionEvent { game_id, ply, line: lines.first() });
            }
            analysis.update(&app, |s| {
                s.done = step.done;
                s.total = step.total;
                s.remaining_s = remaining(step.done, step.total);
            });
        };
        let result = luft_analysis::analyse(pool_ref, &mut store, *config, &game, &settings, &mut on_progress, &follow_play);

        match result {
            Ok((lines, review)) => {
                speed.analysed(started.elapsed().as_millis() as u64, game.moves.len() as u64);
                if let Err(err) = store.save_review(analysis_id, &lines, &review, now_ms()) {
                    eprintln!("[analysis] could not save game {game_id}: {err}");
                    let _ = store.set_analysis_status(analysis_id, "failed", now_ms(), Some(&err.to_string()));
                } else {
                    let _ = app.emit("analysis-done", game_id);
                }
            }
            Err(AnalysisError::Cancelled) => {
                let _ = store.set_analysis_status(analysis_id, "cancelled", now_ms(), None);
            }
            Err(err) => {
                eprintln!("[analysis] game {game_id}: {err}");
                let _ = store.set_analysis_status(analysis_id, "failed", now_ms(), Some(&err.to_string()));
                if matches!(err, AnalysisError::Engine(_)) {
                    pool = None;
                }
            }
        }
        let _ = app.emit("games-changed", ());
    }
}

/// Builds the puzzles of one analysed game and stores them with the scan. Gives way (cancelled,
/// scanned again later) when a game is opened, the background is paused or stopped, or Play is
/// shown.
fn scan_puzzles(
    app: &AppHandle,
    analysis: &Analysis,
    store: &mut Store,
    pool: &Pool,
    game_id: i64,
    nodes: u64,
    speed: &mut Speed,
) -> Result<(), AnalysisError> {
    let scan = PuzzleScan { generator_version: GENERATOR_VERSION, nodes, candidates: 0 };
    let (Some(game), Some(stored)) = (load_game(store, game_id), store.load_review(game_id).ok().flatten()) else {
        let _ = store.save_puzzle_scan(game_id, &scan, &[], now_ms());
        return Ok(());
    };
    let (Some(_), Some(review)) = (game.user, stored.review.as_ref()) else {
        let _ = store.save_puzzle_scan(game_id, &scan, &[], now_ms());
        return Ok(());
    };
    // Progress in games: those scanned with these settings, of those plus the ones waiting.
    let queued = store.puzzle_scan_backlog(GENERATOR_VERSION, nodes).unwrap_or(0);
    let done = store.puzzle_scans_done(GENERATOR_VERSION, nodes).unwrap_or(0) as usize;
    analysis.update(app, |s| {
        *s = AnalysisStatus {
            state: "puzzles".into(),
            game_id: Some(game_id),
            queued,
            done,
            total: done + queued as usize,
            remaining_s: speed.ms_per_scan().map(|ms| (ms * f64::from(queued) / 1000.0).round() as u64),
            ..AnalysisStatus::default()
        }
    });
    // An opened game interrupts only if it still needs its analysis.
    let opened_needs_analysis = || analysis.preempt.swap(false, Ordering::SeqCst) && store.next_to_analyse(analysis.preferred(), false).ok().flatten().is_some();
    // Play shown, paused or stopped: the scan gives way and this game is scanned again later
    // (a few searches lost). Waiting inside the scan instead left the pool paused with the
    // status still saying "Finding puzzles".
    let why = std::cell::Cell::new("");
    let give_way = || {
        let reason = if analysis.play_visible.load(Ordering::SeqCst) {
            "Play shown"
        } else if analysis.held.load(Ordering::SeqCst) {
            "paused"
        } else if analysis.stopped.load(Ordering::SeqCst) {
            "stopped"
        } else if opened_needs_analysis() {
            "a game to analyze was opened"
        } else {
            return false;
        };
        why.set(reason);
        true
    };
    let started = std::time::Instant::now();
    eprintln!("[puzzles] game {game_id}: scanning ({done} of {} games done)", done + queued as usize);
    // The pool may still be paused from an analysis that ended while Play was shown.
    pool.pause(false);
    let found = puzzles::generate(pool, &game, review, &stored.lines, nodes, &give_way, &mut |_, _| {});
    let found = match found {
        Ok(f) => f,
        Err(AnalysisError::Cancelled) => {
            eprintln!("[puzzles] game {game_id}: interrupted ({}), scanned again later", why.get());
            return Ok(());
        }
        Err(err) => {
            eprintln!("[puzzles] game {game_id}: {err}");
            return Err(err);
        }
    };
    let positions: Vec<(String, String)> = found
        .iter()
        .map(|f| {
            let pos = luft_core::review::play_line(game.initial_fen.as_deref(), game.chess960, &game.moves[..f.candidate.index]).map(|(p, _)| p).unwrap_or_default();
            let fen = shakmaty::fen::Fen::from_position(&pos, shakmaty::EnPassantMode::Legal).to_string();
            (fen, puzzle::position_key(&pos))
        })
        .collect();
    let puzzles: Vec<GamePuzzle<'_>> = found
        .iter()
        .zip(&positions)
        .filter_map(|(f, (fen, key))| {
            let p = f.built.result.as_ref().ok()?;
            Some(GamePuzzle { position_index: f.candidate.index, fen: fen.clone(), position_key: key.clone(), phase: f.candidate.phase.id(), puzzle: p })
        })
        .collect();
    speed.scanned(started.elapsed().as_millis() as u64);
    let scan = PuzzleScan { candidates: found.len(), ..scan };
    eprintln!("[puzzles] game {game_id}: {} candidates, {} puzzles, {:.0} s", found.len(), puzzles.len(), started.elapsed().as_secs_f64());
    match store.save_puzzle_scan(game_id, &scan, &puzzles, now_ms()) {
        Ok(added) if added > 0 => {
            let _ = app.emit("puzzles-changed", ());
        }
        Ok(_) => {}
        Err(err) => eprintln!("[puzzles] could not save game {game_id}: {err}"),
    }
    Ok(())
}

fn load_game(store: &Store, game_id: i64) -> Option<GameToAnalyse> {
    let detail = store.game_detail(game_id).ok().flatten()?;
    let g = &detail.game;
    Some(GameToAnalyse {
        initial_fen: detail.initial_fen.clone(),
        chess960: g.variant == "chess960",
        moves: detail.moves.iter().map(|m| m.uci.clone()).collect(),
        ratings: [g.white.rating_before.or(g.white.rating_after), g.black.rating_before.or(g.black.rating_after)],
        user: g.user_color.as_deref().and_then(Side::from_id),
        time_class: g.time_class.as_deref().and_then(TimeClass::from_id),
    })
}
