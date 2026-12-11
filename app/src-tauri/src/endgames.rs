//! Endgame practice: the Syzygy tables and the drill commands.
//!
//! Tables: the basics pack the built-in drills need (about 50 MB) or the full set with up to 5
//! pieces, downloaded only when you ask, one file at a time from the Lichess
//! mirror, resumable, paused while Play is open, each file checked against its SHA-256 before
//! it is used. A folder with tables you already have is read along with them. The tables serve
//! only these drills on the Puzzles screen; nothing here reaches the Play view.
//!
//! Your own positions (checkpoint 3): a scan of your games finds the moves that changed the
//! tables' result; each is a drill from the position before it. Positions with 6 or 7 pieces
//! that no local table has go to the Lichess tablebase API, only when it is turned on.

use std::{
    fs::File,
    io::Read,
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use luft_adapters::{Downloader, Fetched};
use luft_core::endgame::{
    Goal, Probe, Reached, Res, Tablebase,
    drills::{self, Topic},
    lichess::{LichessTablebase, WithApi},
    play,
    scan::{self, Uncovered},
    tables::{self, TableFile},
};
use luft_store::{EndgameAttempt, EndgamePosition, EndgameProgress};
use serde::Serialize;
use sha2::{Digest, Sha256};
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role, Square, fen::Fen, san::San, uci::UciMove};
use tauri::{AppHandle, Emitter, Manager};

use crate::{puzzles::open_store, state::AppState, sync::now_ms};

type CmdResult<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Idle,
    Downloading,
    /// Waiting while Play is open.
    Paused,
    Failed,
}

/// How much of a set of tables is there.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SetState {
    pub files: u32,
    pub present: u32,
    /// The size of the whole set and of what is still missing.
    pub bytes: u64,
    pub missing_bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TablesStatus {
    pub phase: Phase,
    /// `pack` or `full`, while downloading.
    pub set: Option<String>,
    pub files_done: u32,
    pub files_total: u32,
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// The basics pack (every built-in drill) and the full set with up to 5 pieces.
    pub pack: SetState,
    pub full: SetState,
    /// Your own folder and the table files in it.
    pub folder: Option<String>,
    pub folder_files: u32,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Endgames {
    status: Mutex<TablesStatus>,
    running: AtomicBool,
    stop: AtomicBool,
    tb: Mutex<Option<Arc<Tablebase>>>,
    /// The API client with its cache, made the first time it is needed.
    api: Mutex<Option<Arc<LichessTablebase>>>,
    scan: Mutex<ScanStatus>,
    scanning: AtomicBool,
    /// What the last complete scan saw: the games, the tables and the API setting.
    scanned: Mutex<Option<String>>,
}

impl Endgames {
    fn update(&self, app: &AppHandle, f: impl FnOnce(&mut TablesStatus)) {
        let snapshot = match self.status.lock() {
            Ok(mut s) => {
                f(&mut s);
                s.clone()
            }
            Err(_) => return,
        };
        let _ = app.emit("endgame-tables-status", snapshot);
    }

    fn forget_tables(&self) {
        if let Ok(mut tb) = self.tb.lock() {
            *tb = None;
        }
    }

    fn update_scan(&self, app: &AppHandle, f: impl FnOnce(&mut ScanStatus)) {
        let snapshot = match self.scan.lock() {
            Ok(mut s) => {
                f(&mut s);
                s.clone()
            }
            Err(_) => return,
        };
        let _ = app.emit("endgame-scan-status", snapshot);
    }
}

/// The API client when you turned it on.
fn api(app: &AppHandle) -> Option<Arc<LichessTablebase>> {
    let state = app.state::<AppState>();
    let on = state.settings.lock().ok().is_some_and(|s| s.endgames.lichess_api);
    if !on {
        return None;
    }
    let mut api = state.endgames.api.lock().unwrap_or_else(|e| e.into_inner());
    Some(api.get_or_insert_with(|| Arc::new(LichessTablebase::new(state.http.clone(), Some(state.paths.lichess_tablebase_cache())))).clone())
}

/// Runs `f` with the tables: local first, the API for 6 or 7 pieces when it is on. Built-in
/// drills have at most 5 pieces, so for them this is the local tables alone.
fn with_probe<T>(app: &AppHandle, f: impl FnOnce(&dyn Probe) -> T) -> T {
    let tb = tablebase(app);
    let api = api(app);
    f(&WithApi { local: &tb, api: api.as_deref() })
}

fn folder(app: &AppHandle) -> Option<PathBuf> {
    app.state::<AppState>().settings.lock().ok().and_then(|s| s.endgames.folder.clone())
}

/// The tables of the app's folder and your own, opened once and kept.
fn tablebase(app: &AppHandle) -> Arc<Tablebase> {
    let state = app.state::<AppState>();
    let mut cached = state.endgames.tb.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tb) = cached.as_ref() {
        return tb.clone();
    }
    let mut dirs = vec![state.paths.syzygy_dir()];
    dirs.extend(folder(app));
    let tb = Arc::new(Tablebase::open(&dirs));
    *cached = Some(tb.clone());
    tb
}

fn present(dir: &Path, own: Option<&Path>, f: &TableFile) -> bool {
    std::fs::metadata(dir.join(f.name)).is_ok_and(|m| m.len() == f.size) || own.is_some_and(|o| o.join(f.name).is_file())
}

fn set_state(dir: &Path, own: Option<&Path>, files: &[TableFile]) -> SetState {
    let missing: Vec<&TableFile> = files.iter().filter(|f| !present(dir, own, f)).collect();
    SetState {
        files: files.len() as u32,
        present: (files.len() - missing.len()) as u32,
        bytes: files.iter().map(|f| f.size).sum(),
        missing_bytes: missing.iter().map(|f| f.size).sum(),
    }
}

fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let dir = state.paths.syzygy_dir();
    let own = folder(app);
    let pack = set_state(&dir, own.as_deref(), &tables::pack());
    let full = set_state(&dir, own.as_deref(), &tables::all());
    let folder_files = own
        .as_ref()
        .and_then(|o| std::fs::read_dir(o).ok())
        .map(|d| d.filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().ends_with(".rtbw") || e.file_name().to_string_lossy().ends_with(".rtbz")).count() as u32)
        .unwrap_or(0);
    state.endgames.update(app, |s| {
        s.pack = pack;
        s.full = full;
        s.folder = own.map(|o| o.to_string_lossy().into_owned());
        s.folder_files = folder_files;
    });
}

/// What is there, and a download's progress. Also picks up a changed folder setting.
#[tauri::command]
pub fn endgame_tables_status(app: AppHandle) -> TablesStatus {
    let state = app.state::<AppState>();
    if !state.endgames.running.load(Ordering::SeqCst) {
        state.endgames.forget_tables();
        refresh(&app);
    }
    state.endgames.status.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Downloads what is missing of `pack` (the basics) or `full` (every table with up to 5 pieces).
#[tauri::command]
pub fn endgame_tables_download(app: AppHandle, set: String) -> CmdResult<()> {
    if set != "pack" && set != "full" {
        return Err(format!("unknown set {set}"));
    }
    let state = app.state::<AppState>();
    if state.endgames.running.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    state.endgames.stop.store(false, Ordering::SeqCst);
    thread::spawn(move || {
        let result = download(&app, &set);
        let state = app.state::<AppState>();
        state.endgames.forget_tables();
        state.endgames.update(&app, |s| {
            s.set = None;
            match result {
                Ok(()) => {
                    s.phase = Phase::Idle;
                    s.error = None;
                }
                Err(e) => {
                    eprintln!("[endgames] download failed: {e}");
                    s.phase = Phase::Failed;
                    s.error = Some(e);
                }
            }
        });
        state.endgames.running.store(false, Ordering::SeqCst);
        refresh(&app);
    });
    Ok(())
}

/// Stops a download; the files done stay, the one in progress continues next time.
#[tauri::command]
pub fn endgame_tables_stop(app: AppHandle) {
    app.state::<AppState>().endgames.stop.store(true, Ordering::SeqCst);
}

fn sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn download(app: &AppHandle, set: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    let eg = &state.endgames;
    let dir = state.paths.syzygy_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let own = folder(app);
    let files = if set == "full" { tables::all() } else { tables::pack() };
    let missing: Vec<TableFile> = files.into_iter().filter(|f| !present(&dir, own.as_deref(), f)).collect();
    let total: u64 = missing.iter().map(|f| f.size).sum();
    eg.update(app, |s| {
        s.phase = Phase::Downloading;
        s.set = Some(set.to_string());
        s.files_done = 0;
        s.files_total = missing.len() as u32;
        s.bytes_done = 0;
        s.bytes_total = total;
        s.error = None;
    });
    eprintln!("[endgames] downloading {} files ({} bytes)", missing.len(), total);
    let stopped = || eg.stop.load(Ordering::SeqCst);
    let play = || state.analysis.play_visible();
    let downloader = Downloader::new();
    let mut done_before = 0u64;
    for (i, f) in missing.iter().enumerate() {
        let part = dir.join(format!("{}.part", f.name));
        loop {
            if stopped() {
                return Ok(());
            }
            if play() {
                eg.update(app, |s| s.phase = Phase::Paused);
                thread::sleep(Duration::from_secs(1));
                continue;
            }
            eg.update(app, |s| s.phase = Phase::Downloading);
            let mut last = 0u64;
            let fetched = downloader.fetch(&f.url(), &part, &mut |done, _| {
                if done - last >= 1 << 20 {
                    last = done;
                    eg.update(app, |s| s.bytes_done = done_before + done);
                }
                if stopped() || play() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
            })?;
            if let Fetched::Complete(_) = fetched {
                break;
            }
        }
        // Only a file with the right checksum is used; a wrong one is downloaded again next time.
        if sha256(&part)? != f.sha256 {
            Downloader::discard(&part);
            return Err(format!("{} arrived damaged (wrong checksum); try again", f.name));
        }
        std::fs::rename(&part, dir.join(f.name)).map_err(|e| e.to_string())?;
        Downloader::discard(&part);
        done_before += f.size;
        eg.update(app, |s| {
            s.files_done = i as u32 + 1;
            s.bytes_done = done_before;
        });
    }
    eprintln!("[endgames] downloaded {} files", missing.len());
    Ok(())
}

// ---------- Drills ----------

/// The game one of your positions comes from.
#[derive(Clone, Debug, Serialize)]
pub struct DrillGame {
    pub id: i64,
    pub opponent: String,
    pub vs_computer: bool,
    pub played_at: i64,
    pub date_precision: String,
    /// Your move's half-move in the game, counting it.
    pub ply: u32,
    /// Your move there (SAN).
    pub played: String,
    /// The result after it, from your side, when the tables still have it.
    pub after: Option<Res>,
}

/// A drill with your progress: built in, or one of your positions (`game:<id>`).
#[derive(Clone, Debug, Serialize)]
pub struct DrillInfo {
    pub id: String,
    pub topic: Topic,
    pub goal: Goal,
    pub fen: String,
    pub user: &'static str,
    pub progress: EndgameProgress,
    /// The tables it needs are there.
    pub ready: bool,
    /// A new random position on every start (basic mates).
    pub random: bool,
    /// Your positions: the game and your move.
    pub game: Option<DrillGame>,
}

fn color(c: Color) -> &'static str {
    if c.is_white() { "white" } else { "black" }
}

/// Your positions as drills, with their games.
fn own_drills(store: &luft_store::Store, probe: &dyn Probe, progress: &std::collections::HashMap<String, EndgameProgress>) -> CmdResult<Vec<DrillInfo>> {
    let mut out = Vec::new();
    for p in store.endgame_positions().map_err(|e| e.to_string())? {
        let (Ok(pos), Some(goal)) = (position(&p.fen), Goal::parse(&p.goal)) else { continue };
        let Some(detail) = store.game_detail(p.game_id).map_err(|e| e.to_string())? else { continue };
        let g = &detail.game;
        let opponent = match g.user_color.as_deref() {
            Some("white") => g.black.name.clone(),
            Some("black") => g.white.name.clone(),
            _ => format!("{} – {}", g.white.name, g.black.name),
        };
        let mv = UciMove::from_ascii(p.played.as_bytes()).ok().and_then(|u| u.to_move(&pos).ok());
        let played = mv.map(|m| San::from_move(&pos, m).to_string()).unwrap_or_else(|| p.played.clone());
        let ready = probe.result(&pos).is_ok();
        let after = mv.filter(|_| ready).and_then(|m| {
            let mut next = pos.clone();
            next.play_unchecked(m);
            probe.result(&next).ok().map(Res::flip)
        });
        let id = format!("game:{}", p.id);
        out.push(DrillInfo {
            progress: progress.get(&id).cloned().unwrap_or_default(),
            id,
            topic: Topic::Yours,
            goal,
            fen: p.fen.clone(),
            user: color(pos.turn()),
            ready,
            random: false,
            game: Some(DrillGame {
                id: g.id,
                opponent,
                vs_computer: g.vs_computer,
                played_at: g.played_at,
                date_precision: g.date_precision.clone(),
                ply: p.ply,
                played,
                after,
            }),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn endgame_drills(app: AppHandle) -> CmdResult<Vec<DrillInfo>> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = open_store(&app)?;
        let progress = store.endgame_progress().map_err(|e| e.to_string())?;
        with_probe(&app, |probe| {
            let mut list: Vec<DrillInfo> = drills::DRILLS
                .iter()
                .map(|d| {
                    let pos = d.position().ok();
                    DrillInfo {
                        id: d.id.to_string(),
                        topic: d.topic,
                        goal: d.goal,
                        fen: d.fen.to_string(),
                        user: color(d.user()),
                        progress: progress.get(d.id).cloned().unwrap_or_default(),
                        ready: pos.is_some_and(|p| probe.result(&p).is_ok()),
                        random: d.random.is_some(),
                        game: None,
                    }
                })
                .collect();
            list.extend(own_drills(&store, probe, &progress)?);
            Ok(list)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A drill as it starts: its position (new each time for a random drill), the optimum (the
/// tables' line in your moves) and the limit.
#[derive(Clone, Debug, Serialize)]
pub struct Started {
    pub fen: String,
    pub goal: Goal,
    pub user: &'static str,
    pub optimum: Option<u32>,
    pub limit: Option<u32>,
    /// Moves a draw is held for.
    pub hold: u32,
}

/// One of your positions by its drill id (`game:<id>`).
fn own_position(app: &AppHandle, drill: &str) -> CmdResult<Option<EndgamePosition>> {
    let Some(id) = drill.strip_prefix("game:") else { return Ok(None) };
    let id: i64 = id.parse().map_err(|_| format!("unknown drill {drill}"))?;
    open_store(app)?.endgame_position(id).map_err(|e| e.to_string())?.map(Some).ok_or_else(|| format!("unknown drill {drill}"))
}

#[tauri::command]
pub async fn endgame_start(app: AppHandle, drill: String) -> CmdResult<Started> {
    tauri::async_runtime::spawn_blocking(move || {
        let (pos, goal) = match own_position(&app, &drill)? {
            Some(p) => (position(&p.fen)?, Goal::parse(&p.goal).ok_or("unknown goal")?),
            None => {
                let d = drills::find(&drill).ok_or_else(|| format!("unknown drill {drill}"))?;
                let pos = match d.random {
                    Some(min) => drills::random_position(&tablebase(&app), d, min, now_ms() as u64).map_err(|e| e.to_string())?,
                    None => d.position()?,
                };
                (pos, d.goal)
            }
        };
        let optimum = with_probe(&app, |probe| play::optimum(probe, &pos, goal)).map_err(|e| e.to_string())?;
        Ok(Started {
            fen: fen_of(&pos),
            goal,
            user: color(pos.turn()),
            optimum,
            limit: optimum.and_then(|o| play::limit(goal, o)),
            hold: play::HOLD_MOVES,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn position(fen: &str) -> Result<Chess, String> {
    let fen: Fen = fen.parse().map_err(|e| format!("{e}"))?;
    fen.into_position(CastlingMode::Standard).map_err(|e| format!("{e}"))
}

fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

fn uci(m: &Move) -> String {
    UciMove::from_move(*m, CastlingMode::Standard).to_string()
}

/// A move on the board, with its SAN.
#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub uci: String,
    pub san: String,
}

fn step(pos: &Chess, m: &Move) -> Step {
    Step { uci: uci(m), san: San::from_move(pos, *m).to_string() }
}

/// A move that changed the result: shown only now, with one that keeps it.
#[derive(Clone, Debug, Serialize)]
pub struct Mistake {
    pub before: Res,
    pub after: Res,
    pub better: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MoveReply {
    /// Your move, with the promotion piece chosen.
    pub played: Step,
    /// Set when the move changed the result: it is taken back and you try again.
    pub mistake: Option<Mistake>,
    /// The opponent's reply.
    pub reply: Option<Step>,
    /// The goal, when this reached it.
    pub reached: Option<Reached>,
    /// The position after your move (a mistake) or after the reply.
    pub fen: String,
}

fn square(s: &str) -> Result<Square, String> {
    s.parse::<Square>().map_err(|_| format!("not a square: {s}"))
}

#[allow(clippy::too_many_arguments)]
fn played_move(tb: &dyn Probe, fen: &str, from: &str, to: &str, promotion: Option<&str>, goal: Goal, user_moves: u32, seed: u64) -> CmdResult<MoveReply> {
    let pos = position(fen)?;
    let user = pos.turn();
    let promotion = match promotion {
        None => None,
        Some(p) => Some(p.chars().next().and_then(Role::from_char).filter(|r| matches!(r, Role::Queen | Role::Rook | Role::Bishop | Role::Knight)).ok_or_else(|| format!("not a promotion piece: {p}"))?),
    };
    let m = play::resolve(tb, &pos, square(from)?, square(to)?, promotion).map_err(|e| e.to_string())?.ok_or("not a legal move")?;
    let played = step(&pos, &m);
    let judged = play::judge(tb, &pos, &m).map_err(|e| e.to_string())?;
    let mut next = pos.clone();
    next.play_unchecked(m);
    if judged.mistake() {
        let mistake = Mistake { before: judged.before, after: judged.after, better: judged.better.as_ref().map(uci) };
        return Ok(MoveReply { played, mistake: Some(mistake), reply: None, reached: None, fen: fen_of(&next) });
    }
    if let Some(r) = play::reached(tb, &next, &m, goal, user, user_moves).map_err(|e| e.to_string())? {
        return Ok(MoveReply { played, mistake: None, reply: None, reached: Some(r), fen: fen_of(&next) });
    }
    let Some(r) = play::reply(tb, &next, seed).map_err(|e| e.to_string())? else {
        return Ok(MoveReply { played, mistake: None, reply: None, reached: None, fen: fen_of(&next) });
    };
    let reply = step(&next, &r);
    next.play_unchecked(r);
    let reached = play::reached(tb, &next, &r, goal, user, user_moves).map_err(|e| e.to_string())?;
    Ok(MoveReply { played, mistake: None, reply: Some(reply), reached, fen: fen_of(&next) })
}

/// Plays your move: judges it, and unless it changed the result, plays the opponent's reply.
/// `promotion` is the piece picked on the board ("q", "r", "b", "n"); `user_moves` counts this
/// move.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn endgame_move(app: AppHandle, fen: String, from: String, to: String, promotion: Option<String>, goal: Goal, user_moves: u32, seed: u64) -> CmdResult<MoveReply> {
    tauri::async_runtime::spawn_blocking(move || with_probe(&app, |tb| played_move(tb, &fen, &from, &to, promotion.as_deref(), goal, user_moves, seed)))
        .await
        .map_err(|e| e.to_string())?
}

/// The tables' move for the side to move (hints).
#[tauri::command]
pub async fn endgame_hint(app: AppHandle, fen: String) -> CmdResult<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let pos = position(&fen)?;
        Ok(with_probe(&app, |tb| tb.best(&pos)).map_err(|e| e.to_string())?.as_ref().map(uci))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The tables' line from here to the goal, for "Show solution". The cap only guards against a
/// line that never reaches it: the longest drill (bishop and knight) needs about 30 of your moves.
#[tauri::command]
pub async fn endgame_solution(app: AppHandle, fen: String, goal: Goal) -> CmdResult<Vec<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let pos = position(&fen)?;
        let line = with_probe(&app, |tb| play::line(tb, &pos, goal, pos.turn(), 60)).map_err(|e| e.to_string())?;
        Ok(line.iter().map(uci).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Stores a finished attempt and moves the drill on in the repetition.
#[tauri::command]
pub async fn endgame_finish(app: AppHandle, attempt: EndgameAttempt) -> CmdResult<EndgameProgress> {
    if drills::find(&attempt.drill).is_none() && !attempt.drill.starts_with("game:") {
        return Err(format!("unknown drill {}", attempt.drill));
    }
    tauri::async_runtime::spawn_blocking(move || open_store(&app)?.record_endgame_attempt(&attempt, now_ms()).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

// ---------- Your positions: the scan ----------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanPhase {
    #[default]
    Idle,
    Scanning,
    /// Waiting while Play is open.
    Paused,
    Failed,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ScanStatus {
    pub phase: ScanPhase,
    pub games_done: u32,
    pub games_total: u32,
    /// Positions this scan found that were not there before.
    pub added: u32,
    /// Your moves with up to 7 pieces the tables did not cover, by size.
    pub uncovered: Uncovered,
    /// Requests to the Lichess tablebase in this scan.
    pub requests: u32,
    pub error: Option<String>,
    /// When the last scan finished.
    pub finished_at: Option<i64>,
}

#[tauri::command]
pub fn endgame_scan_status(app: AppHandle) -> ScanStatus {
    app.state::<AppState>().endgames.scan.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Scans your games for your positions in the background, unless nothing changed since the
/// last scan (the games, the tables, the API setting). Progress comes as
/// `endgame-scan-status`.
#[tauri::command]
pub fn endgame_scan(app: AppHandle) {
    let state = app.state::<AppState>();
    if state.endgames.scanning.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let state = app.state::<AppState>();
        let started = std::time::Instant::now();
        let result = scan_games(&app);
        state.endgames.update_scan(&app, |s| {
            s.finished_at = Some(now_ms());
            match &result {
                Ok(_) => {
                    s.phase = ScanPhase::Idle;
                    s.error = None;
                }
                Err(e) => {
                    eprintln!("[endgames] scan failed: {e}");
                    s.phase = ScanPhase::Failed;
                    s.error = Some(e.clone());
                }
            }
        });
        if let Ok(Some(n)) = result {
            eprintln!("[endgames] scanned {n} games in {} ms", started.elapsed().as_millis());
        }
        state.endgames.scanning.store(false, Ordering::SeqCst);
    });
}

/// The scan; `None` when nothing changed since the last one.
fn scan_games(app: &AppHandle) -> Result<Option<usize>, String> {
    let state = app.state::<AppState>();
    let eg = &state.endgames;
    let mut store = open_store(app)?;
    let games = store.endgame_scan_games().map_err(|e| e.to_string())?;
    let tb = tablebase(app);
    let api = api(app);
    let probe = WithApi { local: &tb, api: api.as_deref() };
    let seen = format!("{}:{}:{}:{}", games.len(), games.last().map_or(0, |g| g.id), tb.files(), api.is_some());
    if eg.scanned.lock().ok().is_some_and(|s| s.as_deref() == Some(seen.as_str())) {
        return Ok(None);
    }
    let requests_before = api.as_ref().map_or(0, |a| a.requests());
    eg.update_scan(app, |s| {
        *s = ScanStatus { phase: ScanPhase::Scanning, games_total: games.len() as u32, finished_at: s.finished_at, ..ScanStatus::default() };
    });
    let mut uncovered = Uncovered::default();
    let mut added = 0u32;
    for (i, g) in games.iter().enumerate() {
        while state.analysis.play_visible() {
            eg.update_scan(app, |s| s.phase = ScanPhase::Paused);
            thread::sleep(Duration::from_secs(1));
        }
        let mode = if g.chess960 { CastlingMode::Chess960 } else { CastlingMode::Standard };
        let start = match &g.initial_fen {
            Some(f) => match f.parse::<Fen>().ok().and_then(|f| f.into_position::<Chess>(mode).ok()) {
                Some(p) => p,
                None => continue,
            },
            None => Chess::default(),
        };
        let user = if g.user_color == "white" { Color::White } else { Color::Black };
        let (found, unc) = scan::scan_game(&probe, start, &g.moves, user, mode).map_err(|e| e.to_string())?;
        uncovered.add(unc);
        if !found.is_empty() {
            let rows: Vec<(u32, String, String, String)> = found.into_iter().map(|f| (f.ply, f.fen, f.goal.id().to_string(), f.played)).collect();
            added += store.save_endgame_positions(g.id, &rows, now_ms()).map_err(|e| e.to_string())? as u32;
        }
        if (i + 1) % 25 == 0 || i + 1 == games.len() {
            let requests = api.as_ref().map_or(0, |a| a.requests()) - requests_before;
            eg.update_scan(app, |s| {
                s.phase = ScanPhase::Scanning;
                s.games_done = i as u32 + 1;
                s.added = added;
                s.uncovered = uncovered;
                s.requests = requests;
            });
        }
    }
    if let Ok(mut s) = eg.scanned.lock() {
        *s = Some(seen);
    }
    Ok(Some(games.len()))
}
