//! A small UCI client: one engine process, commands in, lines out.
//!
//! Used by the live engine of the analysis board and by the background
//! analysis. Stockfish runs as a separate program (docs/fair-play.md).
//!
//! The engine's output is read on its own thread and handed over through a channel, so the
//! caller can wait for lines with a timeout and react to its own commands in between.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::engine::EngineError;

/// A score from the side to move's point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum Score {
    /// Centipawns.
    Cp(i32),
    /// Mate in n moves; negative: the side to move gets mated.
    Mate(i32),
}

impl Score {
    /// The same score from the other side's point of view.
    pub fn flip(self) -> Score {
        match self {
            Score::Cp(cp) => Score::Cp(-cp),
            Score::Mate(n) => Score::Mate(-n),
        }
    }
}

/// One `info` line with a principal variation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Info {
    pub depth: u32,
    pub multipv: u32,
    pub score: Score,
    /// The score is only a bound (fail high / fail low), not exact.
    pub bound: bool,
    pub nodes: u64,
    pub nps: u64,
    /// Moves in UCI notation.
    pub pv: Vec<String>,
}

/// Parses an `info … pv …` line; other `info` lines (currmove, string, …) give `None`.
pub fn parse_info(line: &str) -> Option<Info> {
    let mut tokens = line.split_whitespace();
    if tokens.next()? != "info" {
        return None;
    }
    let (mut depth, mut multipv, mut score, mut bound, mut nodes, mut nps) = (None, 1, None, false, 0, 0);
    let mut pv = Vec::new();
    while let Some(token) = tokens.next() {
        match token {
            "depth" => depth = tokens.next()?.parse().ok(),
            "multipv" => multipv = tokens.next()?.parse().ok()?,
            "nodes" => nodes = tokens.next()?.parse().ok()?,
            "nps" => nps = tokens.next()?.parse().ok()?,
            "score" => {
                score = match (tokens.next()?, tokens.next()?.parse::<i32>().ok()?) {
                    ("cp", v) => Some(Score::Cp(v)),
                    ("mate", v) => Some(Score::Mate(v)),
                    _ => None,
                }
            }
            "lowerbound" | "upperbound" => bound = true,
            "pv" => {
                pv.extend(tokens.by_ref().map(str::to_owned));
                break;
            }
            // "string" carries free text to the end of the line.
            "string" => return None,
            _ => {}
        }
    }
    (!pv.is_empty()).then_some(Info { depth: depth?, multipv, score: score?, bound, nodes, nps, pv })
}

/// How long a search may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Nodes(u64),
    Depth(u32),
    /// Until `stop`.
    Infinite,
}

/// A running engine process.
pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    pub name: String,
}

/// How long the engine may take for `uciok` / `readyok`.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

impl Engine {
    /// Starts the engine and completes the UCI handshake. `low_priority`: the process runs
    /// with a lower CPU priority (Linux: nice 10; Windows: below normal), for background work.
    pub fn start(path: &Path, low_priority: bool) -> Result<Self, EngineError> {
        let mut command = Command::new(path);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        crate::engine::windows_flags(&mut command, low_priority);
        #[cfg(not(windows))]
        if low_priority {
            lower_priority(&mut command);
        }
        let mut child = command.spawn().map_err(|e| EngineError::Start(e.to_string()))?;
        let stdin = child.stdin.take().ok_or_else(|| EngineError::Start("no stdin".into()))?;
        let stdout = child.stdout.take().ok_or_else(|| EngineError::Start("no stdout".into()))?;
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut engine = Self { child, stdin, lines, name: String::new() };
        engine.send("uci")?;
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        loop {
            let line = engine.next_line_until(deadline)?.ok_or(EngineError::Timeout)?;
            if let Some(name) = line.strip_prefix("id name ") {
                engine.name = name.trim().to_owned();
            } else if line.trim() == "uciok" {
                break;
            }
        }
        Ok(engine)
    }

    pub fn send(&mut self, command: &str) -> Result<(), EngineError> {
        writeln!(self.stdin, "{command}").and_then(|_| self.stdin.flush()).map_err(|e| EngineError::Start(e.to_string()))
    }

    pub fn set_option(&mut self, name: &str, value: impl std::fmt::Display) -> Result<(), EngineError> {
        self.send(&format!("setoption name {name} value {value}"))
    }

    /// `isready` and wait for `readyok`; lines in between are dropped.
    pub fn sync(&mut self) -> Result<(), EngineError> {
        self.send("isready")?;
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        loop {
            match self.next_line_until(deadline)? {
                Some(line) if line.trim() == "readyok" => return Ok(()),
                Some(_) => {}
                None => return Err(EngineError::Timeout),
            }
        }
    }

    /// Sets the position: `fen` (`None` = start position) and the moves played from it.
    pub fn position(&mut self, fen: Option<&str>, moves: &[String]) -> Result<(), EngineError> {
        let mut command = match fen {
            Some(fen) => format!("position fen {fen}"),
            None => "position startpos".to_owned(),
        };
        if !moves.is_empty() {
            command.push_str(" moves ");
            command.push_str(&moves.join(" "));
        }
        self.send(&command)
    }

    pub fn go(&mut self, limit: Limit) -> Result<(), EngineError> {
        self.send(&match limit {
            Limit::Nodes(n) => format!("go nodes {n}"),
            Limit::Depth(d) => format!("go depth {d}"),
            Limit::Infinite => "go infinite".to_owned(),
        })
    }

    /// The next line, waiting at most `timeout`. `Ok(None)` on timeout; an error if the
    /// engine has exited.
    pub fn next_line(&mut self, timeout: Duration) -> Result<Option<String>, EngineError> {
        match self.lines.recv_timeout(timeout) {
            Ok(line) => Ok(Some(line)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(EngineError::Start("the engine exited".into())),
        }
    }

    fn next_line_until(&mut self, deadline: Instant) -> Result<Option<String>, EngineError> {
        self.next_line(deadline.saturating_duration_since(Instant::now()))
    }

    /// Runs a search to its end and returns the last line of every MultiPV rank plus the best
    /// move. `on_info` sees every info line (for progress).
    pub fn search(&mut self, limit: Limit, on_info: impl FnMut(&Info)) -> Result<SearchResult, EngineError> {
        self.go(limit)?;
        self.finish_search(on_info, || true)
    }

    /// Like [`Engine::search`], but stopped as soon as `go_on` says no (asked about every 100
    /// ms); `None` then, and the engine is ready for the next search.
    pub fn search_while(&mut self, limit: Limit, go_on: impl Fn() -> bool) -> Result<Option<SearchResult>, EngineError> {
        if !go_on() {
            return Ok(None);
        }
        self.go(limit)?;
        let result = self.finish_search(|_| {}, &go_on)?;
        Ok(go_on().then_some(result))
    }

    /// Like [`Engine::search`] with `nodes`, but only among `moves` (UCI `searchmoves`).
    pub fn search_among(&mut self, nodes: u64, moves: &[String], on_info: impl FnMut(&Info)) -> Result<SearchResult, EngineError> {
        self.send(&format!("go nodes {nodes} searchmoves {}", moves.join(" ")))?;
        self.finish_search(on_info, || true)
    }

    fn finish_search(&mut self, mut on_info: impl FnMut(&Info), go_on: impl Fn() -> bool) -> Result<SearchResult, EngineError> {
        let mut lines: Vec<Info> = Vec::new();
        let mut stopped = false;
        let mut heard = Instant::now();
        loop {
            if !stopped && !go_on() {
                self.send("stop")?;
                stopped = true;
            }
            let Some(line) = self.next_line(Duration::from_millis(100))? else {
                if heard.elapsed() > Duration::from_secs(600) {
                    return Err(EngineError::Timeout);
                }
                continue;
            };
            heard = Instant::now();
            if let Some(best) = line.strip_prefix("bestmove") {
                let best = best.split_whitespace().next().unwrap_or("(none)").to_owned();
                lines.sort_by_key(|i| i.multipv);
                return Ok(SearchResult { best, lines });
            }
            if let Some(info) = parse_info(&line) {
                on_info(&info);
                if info.bound {
                    continue;
                }
                match lines.iter_mut().find(|i| i.multipv == info.multipv) {
                    Some(slot) => *slot = info,
                    None => lines.push(info),
                }
            }
        }
    }
}

/// Result of a finished search.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SearchResult {
    /// `bestmove` (UCI), `(none)` when there is no legal move.
    pub best: String,
    /// The final line of each MultiPV rank, best first.
    pub lines: Vec<Info>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.send("quit");
        // Give it a moment to exit on its own, then make sure it is gone.
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(unix)]
fn lower_priority(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: setpriority is async-signal-safe and only affects the child about to exec.
    unsafe {
        command.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 10);
            Ok(())
        });
    }
}

#[cfg(not(any(unix, windows)))]
fn lower_priority(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_info_lines() {
        let info = parse_info(
            "info depth 23 seldepth 31 multipv 2 score cp -47 nodes 1000123 nps 612345 hashfull 12 tbhits 0 time 1633 pv e2e4 e7e5 g1f3",
        )
        .unwrap();
        assert_eq!(info.depth, 23);
        assert_eq!(info.multipv, 2);
        assert_eq!(info.score, Score::Cp(-47));
        assert!(!info.bound);
        assert_eq!(info.nodes, 1_000_123);
        assert_eq!(info.pv, ["e2e4", "e7e5", "g1f3"]);

        let mate = parse_info("info depth 12 score mate -3 nodes 5 pv a1a2").unwrap();
        assert_eq!((mate.score, mate.multipv), (Score::Mate(-3), 1));
        assert!(parse_info("info depth 20 score cp 30 lowerbound nodes 9 pv e2e4").unwrap().bound);
        assert_eq!(parse_info("info depth 20 currmove e2e4 currmovenumber 1"), None);
        assert_eq!(parse_info("info string NNUE evaluation using nn-xyz.nnue"), None);
        assert_eq!(parse_info("bestmove e2e4"), None);
        assert_eq!(Score::Mate(3).flip(), Score::Mate(-3));
    }

    /// Runs only where Stockfish is installed.
    #[test]
    fn searches_with_a_real_engine() {
        let Some(path) = crate::engine::find() else { return };
        let starting = crate::engine::TEST_SPAWN.read().unwrap_or_else(|e| e.into_inner());
        let mut engine = Engine::start(&path, true).unwrap();
        drop(starting);
        assert!(engine.name.to_lowercase().contains("stockfish"), "{}", engine.name);
        engine.set_option("Threads", 1).unwrap();
        engine.set_option("MultiPV", 2).unwrap();
        engine.send("ucinewgame").unwrap();
        engine.sync().unwrap();
        // Back-rank mate in one: Rd8#.
        engine.position(Some("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1"), &[]).unwrap();
        let result = engine.search(Limit::Nodes(50_000), |_| {}).unwrap();
        assert_eq!(result.best, "d1d8");
        assert_eq!(result.lines[0].score, Score::Mate(1));
        assert_eq!(result.lines.len(), 2);
        // Moves from the start position.
        engine.position(None, &["e2e4".into(), "e7e5".into()]).unwrap();
        let result = engine.search(Limit::Depth(8), |_| {}).unwrap();
        assert_eq!(result.lines[0].depth, 8);
    }
}
