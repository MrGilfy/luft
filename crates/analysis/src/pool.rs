//! A pool of engine processes for the background analysis: N processes, one thread each, low
//! priority, `ucinewgame` before every position (so a result never depends on what the
//! process searched before), fixed nodes. Searches can be paused (Play view) and cancelled.

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use luft_core::{
    review::Line,
    uci::{Engine, Limit, parse_info},
};

/// One position to search.
#[derive(Clone, Debug)]
pub struct Job {
    /// Returned with the result, to put it back in place.
    pub tag: usize,
    /// `None`: standard start position.
    pub fen: Option<String>,
    /// Moves from `fen` (the history; empty for positions searched on their own).
    pub moves: Vec<String>,
    pub chess960: bool,
    pub nodes: u64,
    pub multipv: u32,
}

pub type JobResult = (usize, Result<Vec<Line>, String>);

struct Queued {
    job: Job,
    generation: u64,
    reply: Sender<JobResult>,
}

#[derive(Default)]
struct State {
    queue: VecDeque<Queued>,
    paused: bool,
    shutdown: bool,
    /// Bumped by `cancel`: jobs of older generations are dropped.
    generation: u64,
}

type Shared = Arc<(Mutex<State>, Condvar)>;

pub struct Pool {
    shared: Shared,
    workers: Vec<JoinHandle<()>>,
    pub engine_name: String,
}

impl Pool {
    /// Starts `processes` engines. Fails if the first one cannot be started.
    pub fn start(path: PathBuf, processes: u32, hash_mb: u32) -> Result<Self, String> {
        // Check the engine once (and learn its name) before starting the workers.
        let probe = Engine::start(&path, true).map_err(|e| e.to_string())?;
        let engine_name = probe.name.clone();
        drop(probe);
        let shared: Shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let workers = (0..processes.max(1))
            .map(|_| {
                let shared = shared.clone();
                let path = path.clone();
                thread::spawn(move || worker(path, hash_mb, shared))
            })
            .collect();
        Ok(Self { shared, workers, engine_name })
    }

    /// Queues jobs; results arrive on the returned channel in any order.
    pub fn submit(&self, jobs: Vec<Job>) -> Receiver<JobResult> {
        let (tx, rx) = mpsc::channel();
        self.submit_to(jobs, &tx);
        rx
    }

    /// Queues jobs whose results go to `tx` (several submissions can share one channel).
    pub fn submit_to(&self, jobs: Vec<Job>, tx: &Sender<JobResult>) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut state) = lock.lock() {
            let generation = state.generation;
            for job in jobs {
                state.queue.push_back(Queued { job, generation, reply: tx.clone() });
            }
            cvar.notify_all();
        }
    }

    /// Paused: no new searches start and running ones stop; their positions are searched again
    /// when the pool resumes.
    pub fn pause(&self, paused: bool) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut state) = lock.lock() {
            state.paused = paused;
            cvar.notify_all();
        }
    }

    pub fn is_paused(&self) -> bool {
        self.shared.0.lock().map(|s| s.paused).unwrap_or(false)
    }

    /// Drops all queued jobs and stops running searches.
    pub fn cancel(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut state) = lock.lock() {
            state.generation += 1;
            state.queue.clear();
            cvar.notify_all();
        }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut state) = lock.lock() {
            state.shutdown = true;
            state.queue.clear();
            cvar.notify_all();
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

enum Outcome {
    Done(Vec<Line>),
    /// Interrupted by a pause: search again later.
    Paused,
    /// Cancelled or shut down: drop.
    Dropped,
}

fn worker(path: PathBuf, hash_mb: u32, shared: Shared) {
    let mut engine: Option<Engine> = None;
    let mut options: Option<(u32, bool)> = None;
    loop {
        let queued = {
            let (lock, cvar) = &*shared;
            let Ok(mut state) = lock.lock() else { return };
            loop {
                if state.shutdown {
                    return;
                }
                if !state.paused
                    && let Some(q) = state.queue.pop_front()
                {
                    if q.generation == state.generation {
                        break q;
                    }
                    continue;
                }
                state = match cvar.wait(state) {
                    Ok(s) => s,
                    Err(_) => return,
                };
            }
        };
        if engine.is_none() {
            match start_engine(&path, hash_mb) {
                Ok(e) => {
                    engine = Some(e);
                    options = None;
                }
                Err(err) => {
                    let _ = queued.reply.send((queued.job.tag, Err(err)));
                    thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
        }
        let e = engine.as_mut().expect("started above");
        match search(e, &queued, &mut options, &shared) {
            Ok(Outcome::Done(lines)) => {
                let _ = queued.reply.send((queued.job.tag, Ok(lines)));
            }
            Ok(Outcome::Paused) => {
                let (lock, cvar) = &*shared;
                if let Ok(mut state) = lock.lock() {
                    state.queue.push_front(queued);
                    cvar.notify_all();
                }
            }
            Ok(Outcome::Dropped) => {}
            Err(err) => {
                engine = None;
                let _ = queued.reply.send((queued.job.tag, Err(err)));
            }
        }
    }
}

fn start_engine(path: &std::path::Path, hash_mb: u32) -> Result<Engine, String> {
    let mut e = Engine::start(path, true).map_err(|e| e.to_string())?;
    e.set_option("Threads", 1).map_err(|e| e.to_string())?;
    e.set_option("Hash", hash_mb).map_err(|e| e.to_string())?;
    Ok(e)
}

fn search(e: &mut Engine, q: &Queued, options: &mut Option<(u32, bool)>, shared: &Shared) -> Result<Outcome, String> {
    let job = &q.job;
    let err = |e: luft_core::engine::EngineError| e.to_string();
    if *options != Some((job.multipv, job.chess960)) {
        e.set_option("MultiPV", job.multipv).map_err(err)?;
        e.set_option("UCI_Chess960", job.chess960).map_err(err)?;
        *options = Some((job.multipv, job.chess960));
    }
    e.send("ucinewgame").map_err(err)?;
    e.sync().map_err(err)?;
    e.position(job.fen.as_deref(), &job.moves).map_err(err)?;
    e.go(Limit::Nodes(job.nodes)).map_err(err)?;
    let mut lines: Vec<Line> = Vec::new();
    let mut interrupted: Option<Outcome> = None;
    loop {
        if interrupted.is_none() {
            let (paused, dropped) = shared
                .0
                .lock()
                .map(|s| (s.paused, s.shutdown || s.generation != q.generation))
                .unwrap_or((false, true));
            if dropped || paused {
                interrupted = Some(if dropped { Outcome::Dropped } else { Outcome::Paused });
                e.send("stop").map_err(err)?;
            }
        }
        let Some(line) = e.next_line(Duration::from_millis(50)).map_err(err)? else { continue };
        if line.starts_with("bestmove") {
            return Ok(interrupted.unwrap_or(Outcome::Done(lines)));
        }
        if let Some(info) = parse_info(&line)
            && !info.bound
        {
            let rank = info.multipv as usize;
            let entry = Line { score: info.score, pv: info.pv, depth: info.depth };
            if lines.len() < rank {
                lines.resize(rank, entry.clone());
            }
            lines[rank - 1] = entry;
        }
    }
}
