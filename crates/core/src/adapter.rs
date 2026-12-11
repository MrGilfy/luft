//! The interface every platform adapter implements (docs/architecture.md).
//!
//! The core never talks to a platform directly. An adapter knows one platform's documented,
//! public API; everything behind it (analysis, puzzles, statistics) only sees our own models.
//!
//! Fetching games is incremental: the adapter keeps its own sync state (an opaque JSON text,
//! e.g. chess.com month ETags or the Lichess time cursor) and hands it to a [`SyncSink`]
//! together with every batch of games, so games and progress are always saved together.
//!
//! HTTP is abstracted behind [`Http`], so adapters can be tested without the network and the
//! core stays free of any HTTP library.

use std::{ops::ControlFlow, time::Duration};

use serde::Serialize;

use crate::{Platform, game::NewGame};

/// What an adapter can do beyond the basics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Capabilities {
    /// Private data (e.g. unlisted games) can be fetched after an optional login.
    pub login_for_private_data: bool,
}

/// A username the platform confirmed to exist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VerifiedAccount {
    pub platform: Platform,
    /// The name as the platform spells it (case may differ from the input).
    pub username: String,
    /// Public profile page.
    pub profile_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", content = "detail", rename_all = "kebab-case")]
pub enum AccountError {
    #[error("not a valid username")]
    InvalidName,
    #[error("no such user")]
    NotFound,
    #[error("the account is closed")]
    Closed,
    #[error("too many requests, try again in a minute")]
    RateLimited,
    #[error("network error: {0}")]
    Network(String),
    #[error("unexpected answer from the platform: {0}")]
    Unexpected(String),
}

/// One platform's documented API, behind a common interface.
pub trait PlatformAdapter: Send + Sync {
    fn platform(&self) -> Platform;

    fn capabilities(&self) -> Capabilities;

    /// Checks that a user exists (one public request, no login).
    fn verify_user(&self, username: &str) -> Result<VerifiedAccount, AccountError>;

    /// Web page of a finished game, for "open on the platform".
    fn game_url(&self, game_id: &str) -> String;

    /// Fetches the user's finished games that are not stored yet. `state` is what the adapter
    /// last handed to [`SyncSink::store`] (`None` before the first sync). Requests are made one
    /// at a time; on a rate limit the adapter waits through the sink and retries once.
    fn fetch_games(&self, username: &str, state: Option<&str>, sink: &mut dyn SyncSink) -> Result<(), FetchError>;
}

/// Where an adapter delivers games while syncing (implemented by the app: stores them,
/// reports progress, knows about cancelling).
pub trait SyncSink {
    /// Stores finished games together with the adapter's new sync state, atomically. An empty
    /// batch just saves the state.
    fn store(&mut self, games: Vec<NewGame>, state: &str) -> Result<(), String>;

    fn event(&mut self, event: SyncEvent);

    fn cancelled(&self) -> bool;

    /// Waits, e.g. after a rate limit. Returns `false` if the sync was cancelled meanwhile.
    fn wait(&mut self, duration: Duration) -> bool;

    /// Current time, UTC ms (injected so tests control it).
    fn now_ms(&self) -> i64;
}

/// Progress of a sync, for the status bar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SyncEvent {
    /// Working on part `done + 1` of `total` (chess.com: monthly archives); `label` names it
    /// (e.g. `2026/09`).
    Step { done: u32, total: u32, label: String },
    /// Games received so far in a stream (Lichess).
    Received { games: u32 },
    /// Paused by the platform's rate limit.
    Paused { seconds: u32 },
    /// Games that were not imported: unsupported variant, aborted, unfinished.
    Skipped { games: u32 },
}

/// The pause after a 429, as both APIs ask for ("waiting one minute").
pub const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", content = "detail", rename_all = "kebab-case")]
pub enum FetchError {
    #[error("cancelled")]
    Cancelled,
    #[error("no such user")]
    NotFound,
    #[error("rate limited by the platform")]
    RateLimited,
    #[error("network error: {0}")]
    Network(String),
    #[error("unexpected answer from the platform: {0}")]
    Unexpected(String),
    #[error("could not store the games: {0}")]
    Store(String),
}

/// Usernames on both platforms consist of ASCII letters, digits, `_` and `-`
/// (Lichess: 2–30 characters, chess.com: 3–25). Checked before any request so user input
/// never ends up unescaped in a URL; the platform decides about the exact length rules.
pub fn validate_username(input: &str) -> Result<&str, AccountError> {
    let name = input.trim();
    let valid_chars = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if (2..=30).contains(&name.len()) && valid_chars {
        Ok(name)
    } else {
        Err(AccountError::InvalidName)
    }
}

/// Answer of an HTTP GET.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub etag: Option<String>,
}

impl HttpResponse {
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self { status, body: body.into(), etag: None }
    }
}

/// Minimal blocking HTTP GET. Implementations send the app's User-Agent and never run
/// requests in parallel (docs/fair-play.md, rule 3).
pub trait Http: Send + Sync {
    /// Network failures are `Err`; any HTTP status (including 304, 404 and 429) is `Ok`.
    fn get(&self, url: &str, accept: &str) -> Result<HttpResponse, String> {
        self.get_conditional(url, accept, None)
    }

    /// GET with `If-None-Match`: the platform answers 304 when nothing changed.
    fn get_conditional(&self, url: &str, accept: &str, if_none_match: Option<&str>) -> Result<HttpResponse, String>;

    /// Streams the body line by line (NDJSON) until it ends or `on_line` breaks. Returns the
    /// HTTP status; bodies of other statuses than 200 are not passed on.
    fn get_lines(&self, url: &str, accept: &str, on_line: &mut dyn FnMut(&str) -> ControlFlow<()>)
    -> Result<u16, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The UI maps these kinds to messages (app/src/lib/ipc.ts, `AccountErrorKind`).
    #[test]
    fn error_kinds_match_the_ui() {
        let kinds: Vec<String> = [
            AccountError::InvalidName,
            AccountError::NotFound,
            AccountError::Closed,
            AccountError::RateLimited,
            AccountError::Network(String::new()),
            AccountError::Unexpected(String::new()),
        ]
        .iter()
        .map(|e| serde_json::to_value(e).unwrap()["kind"].as_str().unwrap().to_owned())
        .collect();
        assert_eq!(kinds, ["invalid-name", "not-found", "closed", "rate-limited", "network", "unexpected"]);
    }

    #[test]
    fn usernames() {
        assert_eq!(validate_username(" Hikaru "), Ok("Hikaru"));
        assert_eq!(validate_username("DrNykterstein"), Ok("DrNykterstein"));
        assert_eq!(validate_username("a_b-c9"), Ok("a_b-c9"));
        for bad in ["", "x", "has space", "../etc", "name?x=1", "ümlaut", &"a".repeat(31)] {
            assert_eq!(validate_username(bad), Err(AccountError::InvalidName), "{bad:?}");
        }
    }
}
