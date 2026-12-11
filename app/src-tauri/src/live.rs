//! Live engine of the analysis board (Review area only).
//!
//! One engine process on its own thread, started on first use with the user's engine
//! settings (threads, hash). The UI asks for a position; the thread stops any running search,
//! starts the new one and reports the lines as the `live-engine` event, at most a few times a
//! second. It is stopped when the UI leaves the review and whenever the Play view is shown
//! (docs/fair-play.md, rule 1: no engine next to a game in progress).

use std::{
    sync::{
        Mutex,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use luft_core::{
    engine,
    uci::{Engine, Info, Limit, Score},
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// Depth at which a live search ends by itself (the user can always step on).
const MAX_DEPTH: u32 = 30;
/// How often lines are sent to the UI at most.
const EMIT_EVERY: Duration = Duration::from_millis(150);

pub enum LiveCommand {
    Analyse { id: u64, fen: Option<String>, moves: Vec<String>, multipv: u32, chess960: bool },
    Stop,
}

#[derive(Clone, Serialize)]
struct LiveLine {
    multipv: u32,
    score: Score,
    pv: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum LiveEvent {
    Lines { id: u64, engine: String, depth: u32, nodes: u64, nps: u64, lines: Vec<LiveLine>, done: bool },
    Stopped { id: u64 },
    Error { id: u64, message: String },
}

#[derive(Default)]
pub struct Live {
    tx: Mutex<Option<Sender<LiveCommand>>>,
}

impl Live {
    pub fn send(&self, app: &AppHandle, command: LiveCommand) {
        let Ok(mut tx) = self.tx.lock() else { return };
        if matches!(command, LiveCommand::Stop) && tx.is_none() {
            return;
        }
        let sender = tx.get_or_insert_with(|| {
            let (sender, receiver) = mpsc::channel();
            let app = app.clone();
            thread::spawn(move || run(app, receiver));
            sender
        });
        let _ = sender.send(command);
    }

    pub fn stop(&self, app: &AppHandle) {
        self.send(app, LiveCommand::Stop);
    }
}

struct Search {
    id: u64,
    lines: Vec<Info>,
    last_emit: Instant,
}

fn run(app: AppHandle, commands: Receiver<LiveCommand>) {
    let mut engine: Option<Engine> = None;
    let mut search: Option<Search> = None;
    loop {
        // Commands first; while idle, block on them.
        let command = if search.is_some() {
            match commands.try_recv() {
                Ok(c) => Some(c),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            match commands.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        };
        if let Some(command) = command {
            if let (Some(e), Some(s)) = (engine.as_mut(), search.take()) {
                finish(e);
                let _ = app.emit("live-engine", LiveEvent::Stopped { id: s.id });
            }
            if let LiveCommand::Analyse { id, fen, moves, multipv, chess960 } = command {
                match start(&app, &mut engine, fen.as_deref(), &moves, multipv, chess960) {
                    Ok(()) => search = Some(Search { id, lines: Vec::new(), last_emit: Instant::now() }),
                    Err(message) => {
                        engine = None;
                        let _ = app.emit("live-engine", LiveEvent::Error { id, message });
                    }
                }
            }
            continue;
        }
        let (Some(e), Some(s)) = (engine.as_mut(), search.as_mut()) else { continue };
        match e.next_line(Duration::from_millis(50)) {
            Ok(Some(line)) => {
                if line.starts_with("bestmove") {
                    emit(&app, e, s, true);
                    search = None;
                } else if let Some(info) = luft_core::uci::parse_info(&line)
                    && !info.bound
                {
                    match s.lines.iter_mut().find(|l| l.multipv == info.multipv) {
                        Some(slot) => *slot = info,
                        None => s.lines.push(info),
                    }
                    if s.last_emit.elapsed() >= EMIT_EVERY {
                        emit(&app, e, s, false);
                    }
                }
            }
            Ok(None) => {}
            Err(err) => {
                let _ = app.emit("live-engine", LiveEvent::Error { id: s.id, message: err.to_string() });
                engine = None;
                search = None;
            }
        }
    }
}

fn emit(app: &AppHandle, engine: &Engine, search: &mut Search, done: bool) {
    search.last_emit = Instant::now();
    let mut lines = search.lines.clone();
    lines.sort_by_key(|l| l.multipv);
    // Report only ranks of the deepest completed iteration, so the list does not mix depths.
    let depth = lines.first().map_or(0, |l| l.depth);
    let (nodes, nps) = lines.iter().map(|l| (l.nodes, l.nps)).max().unwrap_or_default();
    let lines = lines
        .into_iter()
        .filter(|l| l.depth + 1 >= depth)
        .map(|l| LiveLine { multipv: l.multipv, score: l.score, pv: l.pv })
        .collect();
    let _ = app.emit(
        "live-engine",
        LiveEvent::Lines { id: search.id, engine: engine.name.clone(), depth, nodes, nps, lines, done },
    );
}

/// Stops a running search and waits for its `bestmove`.
fn finish(engine: &mut Engine) {
    let _ = engine.send("stop");
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match engine.next_line(Duration::from_millis(100)) {
            Ok(Some(line)) if line.starts_with("bestmove") => return,
            Ok(_) => {}
            Err(_) => return,
        }
    }
}

fn start(
    app: &AppHandle,
    engine: &mut Option<Engine>,
    fen: Option<&str>,
    moves: &[String],
    multipv: u32,
    chess960: bool,
) -> Result<(), String> {
    if engine.is_none() {
        let settings = app.state::<AppState>().settings.lock().map_err(|e| e.to_string())?.engine.clone();
        let path = settings.path.clone().or_else(engine::find).ok_or("no engine found")?;
        let mut started = Engine::start(&path, false).map_err(|e| e.to_string())?;
        started.set_option("Threads", settings.threads).map_err(|e| e.to_string())?;
        started.set_option("Hash", settings.hash_mb).map_err(|e| e.to_string())?;
        *engine = Some(started);
    }
    let e = engine.as_mut().ok_or("no engine")?;
    e.set_option("MultiPV", multipv.clamp(1, 5)).map_err(|e| e.to_string())?;
    e.set_option("UCI_Chess960", chess960).map_err(|e| e.to_string())?;
    e.sync().map_err(|e| e.to_string())?;
    e.position(fen, moves).map_err(|e| e.to_string())?;
    e.go(Limit::Depth(MAX_DEPTH)).map_err(|e| e.to_string())
}
