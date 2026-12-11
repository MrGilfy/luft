//! Platform adapters: chess.com (PubAPI) and Lichess (API), behind
//! [`luft_core::adapter::PlatformAdapter`].
//!
//! Only documented, public endpoints are used, with the app's User-Agent and one request at a
//! time (docs/fair-play.md, rule 3).

mod chesscom;
mod download;
mod http;
mod lichess;
pub mod update;

use std::sync::Arc;

pub use chesscom::Chesscom;
pub use download::{Downloader, Fetched, RemoteFile};
pub use http::{USER_AGENT, UreqHttp};
pub use lichess::{Lichess, PuzzlePerf};
use luft_core::{
    Platform,
    adapter::{AccountError, Http, HttpResponse, PlatformAdapter},
};

/// The adapter for a platform, sharing one HTTP client.
pub fn adapter(platform: Platform, http: Arc<dyn Http>) -> Box<dyn PlatformAdapter> {
    match platform {
        Platform::Chesscom => Box::new(Chesscom::new(http)),
        Platform::Lichess => Box::new(Lichess::new(http)),
    }
}

/// Runs a request; on a 429 waits the documented minute (through the sink, so it can be
/// cancelled) and tries once more.
fn with_rate_limit<T>(
    sink: &mut dyn luft_core::adapter::SyncSink,
    mut request: impl FnMut(&mut dyn luft_core::adapter::SyncSink) -> Result<(u16, T), luft_core::adapter::FetchError>,
) -> Result<(u16, T), luft_core::adapter::FetchError> {
    use luft_core::adapter::{FetchError, RATE_LIMIT_PAUSE, SyncEvent};
    let first = request(sink)?;
    if first.0 != 429 {
        return Ok(first);
    }
    sink.event(SyncEvent::Paused { seconds: RATE_LIMIT_PAUSE.as_secs() as u32 });
    if !sink.wait(RATE_LIMIT_PAUSE) {
        return Err(FetchError::Cancelled);
    }
    match request(sink)? {
        (429, _) => Err(FetchError::RateLimited),
        answer => Ok(answer),
    }
}

/// Maps the HTTP statuses both APIs share; `Ok` only for 200.
fn check_status(response: &HttpResponse) -> Result<(), AccountError> {
    match response.status {
        200 => Ok(()),
        404 | 410 => Err(AccountError::NotFound),
        429 => Err(AccountError::RateLimited),
        status => Err(AccountError::Unexpected(format!("HTTP {status}"))),
    }
}

#[cfg(test)]
mod testing {
    use std::{
        collections::VecDeque,
        ops::ControlFlow,
        sync::Mutex,
        time::Duration,
    };

    use luft_core::{
        adapter::{Http, HttpResponse, SyncEvent, SyncSink},
        game::NewGame,
    };

    /// Answers requests from a list (in order; the last answer repeats) and records them as
    /// `(url, accept, if-none-match)`.
    pub struct FakeHttp {
        responses: Mutex<VecDeque<Result<HttpResponse, String>>>,
        pub requests: Mutex<Vec<(String, String, Option<String>)>>,
    }

    impl FakeHttp {
        pub fn new(status: u16, body: &str) -> Self {
            Self::with(Ok(HttpResponse::new(status, body)))
        }

        pub fn with(response: Result<HttpResponse, String>) -> Self {
            Self::sequence(vec![response])
        }

        pub fn sequence(responses: Vec<Result<HttpResponse, String>>) -> Self {
            Self { responses: Mutex::new(responses.into()), requests: Mutex::new(Vec::new()) }
        }

        pub fn urls(&self) -> Vec<String> {
            self.requests.lock().unwrap().iter().map(|(url, _, _)| url.clone()).collect()
        }

        fn next(&self) -> Result<HttpResponse, String> {
            let mut responses = self.responses.lock().unwrap();
            if responses.len() > 1 { responses.pop_front().unwrap() } else { responses.front().cloned().unwrap() }
        }
    }

    impl Http for FakeHttp {
        fn get_conditional(&self, url: &str, accept: &str, etag: Option<&str>) -> Result<HttpResponse, String> {
            self.requests.lock().unwrap().push((url.to_owned(), accept.to_owned(), etag.map(str::to_owned)));
            self.next()
        }

        fn get_lines(
            &self,
            url: &str,
            accept: &str,
            on_line: &mut dyn FnMut(&str) -> ControlFlow<()>,
        ) -> Result<u16, String> {
            let response = self.get_conditional(url, accept, None)?;
            if response.status == 200 {
                for line in response.body.lines().filter(|l| !l.trim().is_empty()) {
                    if on_line(line).is_break() {
                        break;
                    }
                }
            }
            Ok(response.status)
        }
    }

    /// Records what an adapter delivers. `cancel_after` cancels once that many batches arrived.
    #[derive(Default)]
    pub struct FakeSink {
        pub batches: Vec<(Vec<NewGame>, String)>,
        pub events: Vec<SyncEvent>,
        pub waits: Vec<Duration>,
        pub now: i64,
        pub cancel_after: Option<usize>,
    }

    impl FakeSink {
        pub fn at(now: i64) -> Self {
            Self { now, ..Self::default() }
        }

        pub fn games(&self) -> Vec<&NewGame> {
            self.batches.iter().flat_map(|(games, _)| games).collect()
        }

        pub fn last_state(&self) -> Option<&str> {
            self.batches.last().map(|(_, state)| state.as_str())
        }
    }

    impl SyncSink for FakeSink {
        fn store(&mut self, games: Vec<NewGame>, state: &str) -> Result<(), String> {
            self.batches.push((games, state.to_owned()));
            Ok(())
        }

        fn event(&mut self, event: SyncEvent) {
            self.events.push(event);
        }

        fn cancelled(&self) -> bool {
            self.cancel_after.is_some_and(|n| self.batches.len() >= n)
        }

        fn wait(&mut self, duration: Duration) -> bool {
            self.waits.push(duration);
            true
        }

        fn now_ms(&self) -> i64 {
            self.now
        }
    }
}

/// Talks to the real APIs (one request per platform). Run by hand:
/// `cargo test -p luft-adapters -- --ignored`
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore = "network"]
    fn verifies_known_public_accounts() {
        let http: Arc<dyn Http> = Arc::new(UreqHttp::new());
        let chesscom = adapter(Platform::Chesscom, http.clone()).verify_user("hikaru").unwrap();
        assert_eq!(chesscom.username, "Hikaru");
        let lichess = adapter(Platform::Lichess, http).verify_user("drnykterstein").unwrap();
        assert_eq!(lichess.username, "DrNykterstein");
        let missing = adapter(Platform::Lichess, Arc::new(UreqHttp::new())).verify_user("zz-no-such-user-zz");
        assert_eq!(missing.unwrap_err(), AccountError::NotFound);
    }

    /// Fetches only recent games (state set so that older data counts as done) and checks
    /// that every game parses. A handful of requests in total.
    #[test]
    #[ignore = "network"]
    fn fetches_recent_games() {
        use luft_core::pgn;

        use crate::testing::FakeSink;

        let http: Arc<dyn Http> = Arc::new(UreqHttp::new());
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;

        // Lichess: the last ten days.
        let state = format!("{{\"resume_since\":{}}}", now - 10 * 86_400_000);
        let mut sink = FakeSink::at(now);
        adapter(Platform::Lichess, http.clone()).fetch_games("DrNykterstein", Some(&state), &mut sink).unwrap();
        let lichess = sink.games();
        eprintln!("lichess: {} games, events {:?}", lichess.len(), sink.events);
        for g in &lichess {
            pgn::prepare((*g).clone()).unwrap_or_else(|e| panic!("{}: {e}", g.source_id));
        }

        // chess.com: all months but the newest marked complete.
        let archives: serde_json::Value =
            serde_json::from_str(&http.get(&Chesscom::archives_url("hikaru"), "application/json").unwrap().body).unwrap();
        let months: Vec<String> = archives["archives"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|u| u.as_str().map(|u| u.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/")))
            .collect();
        let done: Vec<String> = months[..months.len() - 1]
            .iter()
            .map(|m| format!("\"{m}\":{{\"etag\":null,\"fetched_at\":0,\"complete\":true}}"))
            .collect();
        let state = format!("{{\"months\":{{{}}}}}", done.join(","));
        let mut sink = FakeSink::at(now);
        adapter(Platform::Chesscom, http).fetch_games("hikaru", Some(&state), &mut sink).unwrap();
        let chesscom = sink.games();
        eprintln!("chess.com: {} games, events {:?}", chesscom.len(), sink.events);
        assert!(!chesscom.is_empty());
        for g in &chesscom {
            pgn::prepare((*g).clone()).unwrap_or_else(|e| panic!("{}: {e}", g.source_id));
        }
    }
}
