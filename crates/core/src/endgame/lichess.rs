//! The Lichess tablebase API: results for your own positions with 6 or 7
//! pieces that no local table has, only when you turn it on.
//!
//! - One request at a time (the app's shared client), with our User-Agent.
//! - After HTTP 429 no request for a full minute (Lichess API tips).
//! - Every answer is kept in a cache file, so a position is asked only once. An answer also
//!   gives the result after each legal move, so judging a move costs one request.
//!
//! Only `GET /standard?fen=…` is used, the documented endpoint. The server (lila-tablebase) is
//! AGPL-3.0; we only call it.

use std::{
    collections::HashMap,
    fs::OpenOptions,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Move, Position, fen::Fen, uci::UciMove};

use super::play::{Probe, Res, TbError, Tablebase, after};
use crate::adapter::Http;

const URL: &str = "https://tablebase.lichess.ovh/standard?fen=";
/// After HTTP 429, no request for a full minute.
const BACKOFF: Duration = Duration::from_secs(60);
/// The API covers up to 7 pieces; we ask it only for 6 and 7, the local tables do the rest.
pub const API_PIECES: std::ops::RangeInclusive<usize> = 6..=7;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MoveAnswer {
    uci: String,
    /// The result after the move, for the side to move then.
    category: String,
    dtz: Option<i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Answer {
    category: String,
    dtz: Option<i32>,
    /// Best first.
    moves: Vec<MoveAnswer>,
}

/// One line of the cache file.
#[derive(Serialize, Deserialize)]
struct CacheLine {
    fen: String,
    #[serde(flatten)]
    answer: Answer,
}

/// What is known about a position: from its own answer (with the moves), or from its parent's.
#[derive(Clone, Debug)]
struct Known {
    category: String,
    dtz: Option<i32>,
    moves: Option<Vec<MoveAnswer>>,
}

pub struct LichessTablebase {
    http: Arc<dyn Http>,
    cache_file: Option<PathBuf>,
    known: Mutex<HashMap<String, Known>>,
    wait_until: Mutex<Option<Instant>>,
    requests: AtomicU32,
}

/// The position's key: board, side to move, castling and en passant. The move counters do not
/// change a result (the tables count the 50-move rule from a capture or pawn move).
fn key(pos: &Chess) -> String {
    let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
    fen.split(' ').take(4).collect::<Vec<_>>().join(" ")
}

fn res(category: &str) -> Result<Res, TbError> {
    match category {
        "win" | "maybe-win" => Ok(Res::Win),
        "loss" | "maybe-loss" => Ok(Res::Loss),
        // A cursed win or blessed loss is a draw with the 50-move rule, as in the local tables.
        "draw" | "cursed-win" | "blessed-loss" => Ok(Res::Draw),
        other => Err(TbError::Missing(format!("this position (the Lichess tablebase answered {other})"))),
    }
}

impl LichessTablebase {
    /// `cache_file`: where answers are kept between runs (read now, appended to later).
    pub fn new(http: Arc<dyn Http>, cache_file: Option<PathBuf>) -> Self {
        let tb = Self { http, cache_file, known: Mutex::new(HashMap::new()), wait_until: Mutex::new(None), requests: AtomicU32::new(0) };
        if let Some(file) = tb.cache_file.as_ref().and_then(|f| std::fs::File::open(f).ok()) {
            let mut known = tb.known.lock().unwrap_or_else(|e| e.into_inner());
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                if let Ok(c) = serde_json::from_str::<CacheLine>(&line) {
                    learn(&mut known, &c.fen, c.answer);
                }
            }
        }
        tb
    }

    /// Requests sent since this was made.
    pub fn requests(&self) -> u32 {
        self.requests.load(Ordering::Relaxed)
    }

    fn known(&self, pos: &Chess, with_moves: bool) -> Result<Known, TbError> {
        let k = key(pos);
        if let Some(known) = self.known.lock().unwrap_or_else(|e| e.into_inner()).get(&k)
            && (!with_moves || known.moves.is_some())
        {
            return Ok(known.clone());
        }
        let answer = self.fetch(&k)?;
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        learn(&mut known, &k, answer.clone());
        if let Some(path) = &self.cache_file {
            let line = serde_json::to_string(&CacheLine { fen: k.clone(), answer }).map_err(|e| TbError::Probe(e.to_string()))?;
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            // A cache that cannot be written only means asking again next time.
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(f, "{line}");
            }
        }
        known.get(&k).cloned().ok_or_else(|| TbError::Probe("the answer was lost".into()))
    }

    fn fetch(&self, key: &str) -> Result<Answer, TbError> {
        {
            let mut wait = self.wait_until.lock().unwrap_or_else(|e| e.into_inner());
            match *wait {
                Some(t) if Instant::now() < t => return Err(TbError::Probe("the Lichess tablebase asked to wait; try again in a minute".into())),
                Some(_) => *wait = None,
                None => {}
            }
        }
        self.requests.fetch_add(1, Ordering::Relaxed);
        let url = format!("{URL}{}_0_1", key.replace(' ', "_"));
        let response = self.http.get(&url, "application/json").map_err(|e| TbError::Probe(format!("the Lichess tablebase did not answer: {e}")))?;
        match response.status {
            200 => serde_json::from_str(&response.body).map_err(|e| TbError::Probe(format!("the Lichess tablebase sent an answer we cannot read: {e}"))),
            429 => {
                *self.wait_until.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + BACKOFF);
                Err(TbError::Probe("the Lichess tablebase asked to wait; try again in a minute".into()))
            }
            status => Err(TbError::Probe(format!("the Lichess tablebase answered HTTP {status}"))),
        }
    }
}

/// Keeps an answer, and what it says about the position after each move.
fn learn(known: &mut HashMap<String, Known>, fen: &str, answer: Answer) {
    if let Ok(pos) = fen.parse::<Fen>().map_err(|_| ()).and_then(|f| f.into_position::<Chess>(CastlingMode::Standard).map_err(|_| ())) {
        for m in &answer.moves {
            let Ok(mv) = UciMove::from_ascii(m.uci.as_bytes()).map_err(|_| ()).and_then(|u| u.to_move(&pos).map_err(|_| ())) else { continue };
            known.entry(key(&after(&pos, &mv))).or_insert(Known { category: m.category.clone(), dtz: m.dtz, moves: None });
        }
    }
    known.insert(fen.to_string(), Known { category: answer.category, dtz: answer.dtz, moves: Some(answer.moves) });
}

impl Probe for LichessTablebase {
    fn result(&self, pos: &Chess) -> Result<Res, TbError> {
        if pos.is_checkmate() {
            return Ok(Res::Loss);
        }
        if pos.is_stalemate() || pos.is_insufficient_material() {
            return Ok(Res::Draw);
        }
        res(&self.known(pos, false)?.category)
    }

    fn dtz(&self, pos: &Chess) -> Result<i32, TbError> {
        if pos.is_checkmate() {
            return Ok(0);
        }
        self.known(pos, false)?.dtz.ok_or_else(|| TbError::Missing("this position (no distance from the Lichess tablebase)".into()))
    }

    fn best(&self, pos: &Chess) -> Result<Option<Move>, TbError> {
        if pos.is_game_over() {
            return Ok(None);
        }
        let known = self.known(pos, true)?;
        let Some(first) = known.moves.as_ref().and_then(|m| m.first()) else { return Ok(None) };
        let uci = UciMove::from_ascii(first.uci.as_bytes()).map_err(|e| TbError::Probe(e.to_string()))?;
        Ok(Some(uci.to_move(pos).map_err(|e| TbError::Probe(e.to_string()))?))
    }

    fn costly(&self, _pos: &Chess) -> bool {
        true
    }
}

/// Your own positions: the local tables first, the API for 6 or 7 pieces they do not cover
/// (only when it is turned on).
pub struct WithApi<'a> {
    pub local: &'a Tablebase,
    pub api: Option<&'a LichessTablebase>,
}

impl WithApi<'_> {
    fn ask<T>(&self, pos: &Chess, local: impl Fn(&Tablebase) -> Result<T, TbError>, api: impl Fn(&LichessTablebase) -> Result<T, TbError>) -> Result<T, TbError> {
        match local(self.local) {
            Err(e) if e.not_covered() => match self.api.filter(|_| API_PIECES.contains(&pos.board().occupied().count())) {
                Some(a) => api(a),
                None => Err(e),
            },
            r => r,
        }
    }
}

impl Probe for WithApi<'_> {
    fn result(&self, pos: &Chess) -> Result<Res, TbError> {
        self.ask(pos, |t| t.result(pos), |a| a.result(pos))
    }
    fn dtz(&self, pos: &Chess) -> Result<i32, TbError> {
        self.ask(pos, |t| t.dtz(pos), |a| a.dtz(pos))
    }
    fn best(&self, pos: &Chess) -> Result<Option<Move>, TbError> {
        self.ask(pos, |t| t.best(pos), |a| a.best(pos))
    }
    fn costly(&self, pos: &Chess) -> bool {
        self.api.is_some() && API_PIECES.contains(&pos.board().occupied().count()) && self.local.result(pos).is_err_and(|e| e.not_covered())
    }
}

#[cfg(test)]
mod tests {
    use std::ops::ControlFlow;

    use super::*;
    use crate::adapter::HttpResponse;

    /// Answers from a list, counting the requests; 429 when the list says so.
    struct Fake {
        answers: Mutex<Vec<(u16, String)>>,
        urls: Mutex<Vec<String>>,
    }

    impl Http for Fake {
        fn get_conditional(&self, url: &str, _accept: &str, _etag: Option<&str>) -> Result<HttpResponse, String> {
            self.urls.lock().unwrap().push(url.to_string());
            let (status, body) = self.answers.lock().unwrap().remove(0);
            Ok(HttpResponse { status, body, etag: None })
        }
        fn get_lines(&self, _: &str, _: &str, _: &mut dyn FnMut(&str) -> ControlFlow<()>) -> Result<u16, String> {
            unreachable!()
        }
    }

    fn pos(fen: &str) -> Chess {
        fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap()
    }

    // Saavedra, 6 pieces only in name: the format is the same for any position.
    const START: &str = "8/8/1KP5/3r4/8/8/8/k7 w - - 0 1";
    const ANSWER: &str = r#"{"checkmate":false,"dtz":1,"precise_dtz":1,"dtm":51,"category":"win","moves":[
        {"uci":"c6c7","san":"c7","category":"loss","dtz":-10,"zeroing":true},
        {"uci":"b6a6","san":"Ka6","category":"draw","dtz":0},
        {"uci":"b6b7","san":"Kb7","category":"cursed-win","dtz":101}]}"#;

    #[test]
    fn one_request_gives_the_result_after_each_move_and_is_cached_in_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache.ndjson");
        let http = Arc::new(Fake { answers: Mutex::new(vec![(200, ANSWER.into())]), urls: Mutex::new(vec![]) });
        let tb = LichessTablebase::new(http.clone(), Some(cache.clone()));
        let p = pos(START);
        assert_eq!(tb.result(&p).unwrap(), Res::Win);
        let best = tb.best(&p).unwrap().unwrap();
        assert_eq!(best.to().to_string(), "c7");
        assert_eq!(tb.result(&after(&p, &best)).unwrap(), Res::Loss, "the side to move after c7 loses");
        let kb7 = UciMove::from_ascii(b"b6b7").unwrap().to_move(&p).unwrap();
        assert_eq!(tb.result(&after(&p, &kb7)).unwrap(), Res::Draw, "a cursed win is a draw");
        assert_eq!(tb.requests(), 1);
        assert_eq!(http.urls.lock().unwrap()[0], "https://tablebase.lichess.ovh/standard?fen=8/8/1KP5/3r4/8/8/8/k7_w_-_-_0_1");
        // A new run reads the file and asks nothing.
        let again = LichessTablebase::new(Arc::new(Fake { answers: Mutex::new(vec![]), urls: Mutex::new(vec![]) }), Some(cache));
        assert_eq!(again.result(&after(&p, &best)).unwrap(), Res::Loss);
        assert_eq!(again.best(&p).unwrap(), Some(best));
        assert_eq!(again.requests(), 0);
    }

    #[test]
    fn after_429_it_waits_instead_of_asking_again() {
        let http = Arc::new(Fake { answers: Mutex::new(vec![(429, String::new()), (200, ANSWER.into())]), urls: Mutex::new(vec![]) });
        let tb = LichessTablebase::new(http.clone(), None);
        assert!(tb.result(&pos(START)).is_err());
        assert!(tb.result(&pos(START)).is_err(), "no second request within the minute");
        assert_eq!(http.urls.lock().unwrap().len(), 1);
    }

    #[test]
    fn categories_count_the_50_move_rule() {
        assert_eq!(res("cursed-win").unwrap(), Res::Draw);
        assert_eq!(res("blessed-loss").unwrap(), Res::Draw);
        assert_eq!(res("maybe-loss").unwrap(), Res::Loss);
        assert!(res("unknown").unwrap_err().not_covered());
    }
}
