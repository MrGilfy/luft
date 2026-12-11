//! Lichess via its official API. Public data needs no login.
//! Docs: <https://lichess.org/api>

use std::{ops::ControlFlow, sync::Arc};

use luft_core::{
    Platform,
    adapter::{
        AccountError, Capabilities, FetchError, Http, PlatformAdapter, SyncEvent, SyncSink, VerifiedAccount,
        validate_username,
    },
    game::{GameResult, NewGame, Player, Side, Source, Termination, TimeClass, TimeControl},
};
use serde::{Deserialize, Serialize};

const SITE: &str = "https://lichess.org";

pub struct Lichess {
    http: Arc<dyn Http>,
}

impl Lichess {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self { http }
    }

    pub fn user_url(username: &str) -> String {
        format!("{SITE}/api/user/{username}")
    }
}

/// Games are stored in batches of this size while the export streams.
const BATCH: usize = 100;
/// Games still running at the last sync started before it; fetch this far back again.
const OVERLAP_MS: i64 = 24 * 3600 * 1000;
/// Correspondence games can run for weeks; they get their own, longer overlap.
const CORRESPONDENCE_OVERLAP_MS: i64 = 60 * 24 * 3600 * 1000;

/// Our sync state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    /// Start time of the last complete sync.
    #[serde(default)]
    completed_until: Option<i64>,
    /// `createdAt` of the newest stored game of an interrupted sync (resume from there).
    #[serde(default)]
    resume_since: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiGame {
    id: String,
    #[serde(default)]
    rated: Option<bool>,
    variant: String,
    speed: String,
    created_at: i64,
    #[serde(default)]
    last_move_at: Option<i64>,
    status: String,
    players: Players,
    #[serde(default)]
    winner: Option<String>,
    #[serde(default)]
    opening: Option<ApiOpening>,
    #[serde(default)]
    clock: Option<ApiClock>,
    #[serde(default)]
    days_per_turn: Option<u32>,
    #[serde(default)]
    pgn: Option<String>,
}

#[derive(Deserialize)]
struct Players {
    white: ApiPlayer,
    black: ApiPlayer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiPlayer {
    #[serde(default)]
    user: Option<LightUser>,
    #[serde(default)]
    rating: Option<i32>,
    #[serde(default)]
    rating_diff: Option<i32>,
    #[serde(default)]
    ai_level: Option<u32>,
    #[serde(default)]
    analysis: Option<ApiAnalysis>,
}

#[derive(Deserialize)]
struct LightUser {
    name: String,
    /// "BOT" for bot accounts.
    #[serde(default)]
    title: Option<String>,
}

#[derive(Deserialize)]
struct ApiAnalysis {
    #[serde(default)]
    accuracy: Option<f64>,
}

#[derive(Deserialize)]
struct ApiOpening {
    eco: String,
    name: String,
}

#[derive(Deserialize)]
struct ApiClock {
    initial: u32,
    increment: u32,
}

impl ApiPlayer {
    fn into_player(self, rated: bool) -> (Player, Option<f64>) {
        let name = match (self.user, self.ai_level) {
            (Some(user), _) => user.name,
            (None, Some(level)) => format!("Stockfish level {level}"),
            (None, None) => "?".to_owned(),
        };
        let after = match (self.rating, self.rating_diff) {
            (Some(r), Some(d)) => Some(r + d),
            (Some(r), None) if !rated => Some(r),
            _ => None,
        };
        let player = Player { name, rating_before: self.rating, rating_after: after, rating_before_estimated: false };
        (player, self.analysis.and_then(|a| a.accuracy))
    }
}

/// A game of the export in our model, or `None` if it is not imported.
fn convert(game: ApiGame, account: &str) -> Option<NewGame> {
    if !matches!(game.variant.as_str(), "standard" | "chess960" | "fromPosition") {
        return None;
    }
    if matches!(game.status.as_str(), "created" | "started" | "aborted" | "noStart") {
        return None;
    }
    let result = match game.winner.as_deref() {
        Some("white") => GameResult::WhiteWins,
        Some("black") => GameResult::BlackWins,
        _ => GameResult::Draw,
    };
    let termination = match game.status.as_str() {
        "mate" => Termination::Checkmate,
        "resign" => Termination::Resignation,
        "outoftime" if result == GameResult::Draw => Termination::TimeoutVsInsufficient,
        "outoftime" => Termination::Timeout,
        // Lichess "timeout": the opponent left and the win was claimed.
        "timeout" => Termination::Abandoned,
        "stalemate" => Termination::Stalemate,
        "insufficientMaterialClaim" => Termination::InsufficientMaterial,
        "draw" => Termination::Draw,
        _ => Termination::Other,
    };
    let rated = game.rated.unwrap_or(false);
    // The Lichess AI or a bot account (title BOT).
    let bot = |p: &ApiPlayer| p.ai_level.is_some() || p.user.as_ref().and_then(|u| u.title.as_deref()) == Some("BOT");
    let vs_computer = bot(&game.players.white) || bot(&game.players.black);
    let mut g = NewGame::new(Source::Lichess, game.id.clone(), game.pgn?, result);
    g.vs_computer = vs_computer;
    let (white, white_accuracy) = game.players.white.into_player(rated);
    let (black, black_accuracy) = game.players.black.into_player(rated);
    g.white = white;
    g.black = black;
    g.source_accuracy_white = white_accuracy;
    g.source_accuracy_black = black_accuracy;
    g.user_color = if g.white.name.eq_ignore_ascii_case(account) {
        Some(Side::White)
    } else if g.black.name.eq_ignore_ascii_case(account) {
        Some(Side::Black)
    } else {
        None
    };
    let perspective = if g.user_color == Some(Side::Black) { "/black" } else { "" };
    g.url = Some(format!("{SITE}/{}{perspective}", game.id));
    g.account = Some(account.to_owned());
    g.rated = game.rated;
    (g.clock, g.time_control) = match (game.clock, game.days_per_turn) {
        (Some(c), _) => (
            TimeControl { base_s: Some(c.initial), increment_s: Some(c.increment), days_per_turn: None },
            Some(format!("{}+{}", c.initial, c.increment)),
        ),
        (None, Some(days)) => {
            (TimeControl { days_per_turn: Some(days), ..TimeControl::default() }, Some(format!("{days} days")))
        }
        // No clock and no days per move: an unlimited game (e.g. against the computer).
        (None, None) => (TimeControl::default(), Some("unlimited".to_owned())),
    };
    let unlimited = g.time_control.as_deref() == Some("unlimited");
    g.time_class = match game.speed.as_str() {
        "ultraBullet" => Some(TimeClass::Ultrabullet),
        "bullet" => Some(TimeClass::Bullet),
        "blitz" => Some(TimeClass::Blitz),
        "rapid" => Some(TimeClass::Rapid),
        "classical" => Some(TimeClass::Classical),
        _ if unlimited => None,
        "correspondence" => Some(TimeClass::Daily),
        _ => g.clock.time_class(),
    };
    g.termination = termination;
    g.started_at = Some(game.created_at);
    g.ended_at = game.last_move_at;
    if let Some(opening) = game.opening {
        g.source_eco = Some(opening.eco);
        g.source_opening = Some(opening.name);
    }
    Some(g)
}

impl Lichess {
    pub fn export_url(username: &str, since: Option<i64>, perf_type: Option<&str>) -> String {
        let mut url = format!(
            "{SITE}/api/games/user/{username}?sort=dateAsc&clocks=true&evals=true&accuracy=true&opening=true&pgnInJson=true"
        );
        if let Some(since) = since {
            url.push_str(&format!("&since={}", since.max(1_356_998_400_070)));
        }
        if let Some(perf) = perf_type {
            url.push_str(&format!("&perfType={perf}"));
        }
        url
    }

    /// Streams one export request into the sink in batches. `track_resume`: move the resume
    /// point with every batch (the main request; the correspondence request does not).
    fn stream(
        &self,
        url: &str,
        name: &str,
        state: &mut State,
        track_resume: bool,
        sink: &mut dyn SyncSink,
    ) -> Result<(), FetchError> {
        let mut received = 0u32;
        let mut skipped = 0u32;
        let (status, outcome) = crate::with_rate_limit(sink, |sink| {
            let mut batch: Vec<NewGame> = Vec::new();
            let mut newest: Option<i64> = None;
            let mut failure: Option<FetchError> = None;
            let flush = |batch: &mut Vec<NewGame>, newest: Option<i64>, state: &mut State, sink: &mut dyn SyncSink| {
                if track_resume && newest.is_some() {
                    state.resume_since = newest;
                }
                let text = serde_json::to_string(state).map_err(|e| FetchError::Unexpected(e.to_string()))?;
                sink.store(std::mem::take(batch), &text).map_err(FetchError::Store)
            };
            let status = self
                .http
                .get_lines(url, "application/x-ndjson", &mut |line| {
                    if sink.cancelled() {
                        failure = Some(FetchError::Cancelled);
                        return ControlFlow::Break(());
                    }
                    let game: ApiGame = match serde_json::from_str(line) {
                        Ok(game) => game,
                        Err(err) => {
                            failure = Some(FetchError::Unexpected(err.to_string()));
                            return ControlFlow::Break(());
                        }
                    };
                    received += 1;
                    newest = Some(newest.map_or(game.created_at, |n| n.max(game.created_at)));
                    match convert(game, name) {
                        Some(g) => batch.push(g),
                        None => skipped += 1,
                    }
                    if batch.len() >= BATCH {
                        if let Err(err) = flush(&mut batch, newest, state, sink) {
                            failure = Some(err);
                            return ControlFlow::Break(());
                        }
                        sink.event(SyncEvent::Received { games: received });
                    }
                    ControlFlow::Continue(())
                })
                .map_err(FetchError::Network)?;
            // Whatever arrived is kept, also when the stream was cut off or cancelled.
            if status == 200 && (!batch.is_empty() || newest.is_some()) {
                flush(&mut batch, newest, state, sink)?;
            }
            Ok((status, failure))
        })?;
        sink.event(SyncEvent::Received { games: received });
        if skipped > 0 {
            sink.event(SyncEvent::Skipped { games: skipped });
        }
        match (status, outcome) {
            (_, Some(err)) => Err(err),
            (200, None) => Ok(()),
            (404, None) => Err(FetchError::NotFound),
            (other, None) => Err(FetchError::Unexpected(format!("HTTP {other}"))),
        }
    }
}

/// Your puzzle rating on Lichess: rating, deviation and puzzles played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PuzzlePerf {
    pub rating: f64,
    pub deviation: f64,
    pub games: u32,
}

#[derive(Deserialize, Default)]
struct Perfs {
    #[serde(default)]
    puzzle: Option<Perf>,
}

#[derive(Deserialize)]
struct Perf {
    #[serde(default)]
    games: u32,
    #[serde(default)]
    rating: f64,
    #[serde(default)]
    rd: f64,
}

impl Lichess {
    /// The account's puzzle rating from its public profile (`perfs.puzzle`); `None` when it
    /// has none.
    pub fn puzzle_perf(&self, username: &str) -> Result<Option<PuzzlePerf>, AccountError> {
        let name = validate_username(username)?;
        let response = self.http.get(&Self::user_url(name), "application/json").map_err(AccountError::Network)?;
        crate::check_status(&response)?;
        let user: User = serde_json::from_str(&response.body).map_err(|e| AccountError::Unexpected(e.to_string()))?;
        Ok(user.perfs.puzzle.map(|p| PuzzlePerf { rating: p.rating, deviation: p.rd, games: p.games }))
    }
}

/// The fields of `/api/user/{username}` we need.
#[derive(Deserialize)]
struct User {
    #[serde(default)]
    perfs: Perfs,
    username: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    closed: bool,
}

impl PlatformAdapter for Lichess {
    fn platform(&self) -> Platform {
        Platform::Lichess
    }

    fn capabilities(&self) -> Capabilities {
        // OAuth for private data is possible on Lichess.
        Capabilities { login_for_private_data: true }
    }

    fn verify_user(&self, username: &str) -> Result<VerifiedAccount, AccountError> {
        let name = validate_username(username)?;
        let response = self
            .http
            .get(&Self::user_url(name), "application/json")
            .map_err(AccountError::Network)?;
        crate::check_status(&response)?;
        let user: User =
            serde_json::from_str(&response.body).map_err(|e| AccountError::Unexpected(e.to_string()))?;
        if user.disabled || user.closed {
            return Err(AccountError::Closed);
        }
        let profile_url = user.url.unwrap_or_else(|| format!("{SITE}/@/{}", user.username));
        Ok(VerifiedAccount { platform: Platform::Lichess, username: user.username, profile_url })
    }

    fn game_url(&self, game_id: &str) -> String {
        format!("{SITE}/{game_id}")
    }

    fn fetch_games(&self, username: &str, state: Option<&str>, sink: &mut dyn SyncSink) -> Result<(), FetchError> {
        let name = validate_username(username).map_err(|_| FetchError::NotFound)?;
        let started = sink.now_ms();
        let mut state: State = state.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
        let previous = state.completed_until;

        let since = state.resume_since.or(previous.map(|t| t - OVERLAP_MS));
        match self.stream(&Self::export_url(name, since, None), name, &mut state, true, sink) {
            // Lichess also answers 404 to requests it refuses (e.g. without a proper
            // User-Agent). Only call the account missing if the user check agrees.
            Err(FetchError::NotFound) => {
                return Err(match self.verify_user(name) {
                    Err(AccountError::NotFound) | Err(AccountError::Closed) => FetchError::NotFound,
                    _ => FetchError::Unexpected("Lichess refused the game export (HTTP 404)".into()),
                });
            }
            other => other?,
        }
        if let Some(done) = previous {
            let since = Some(done - CORRESPONDENCE_OVERLAP_MS);
            self.stream(&Self::export_url(name, since, Some("correspondence")), name, &mut state, false, sink)?;
        }

        let done = State { completed_until: Some(started), resume_since: None };
        let text = serde_json::to_string(&done).map_err(|e| FetchError::Unexpected(e.to_string()))?;
        sink.store(Vec::new(), &text).map_err(FetchError::Store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeHttp;

    const USER: &str = r#"{"id":"drnykterstein","username":"DrNykterstein","perfs":{},"createdAt":1,
        "profile":{},"seenAt":1,"playTime":{"total":1,"tv":0},"url":"https://lichess.org/@/DrNykterstein",
        "count":{"all":1}}"#;

    #[test]
    fn verifies_with_the_platform_spelling() {
        let http = Arc::new(FakeHttp::new(200, USER));
        let account = Lichess::new(http.clone()).verify_user("drnykterstein").unwrap();
        assert_eq!(account.username, "DrNykterstein");
        assert_eq!(account.profile_url, "https://lichess.org/@/DrNykterstein");
        assert_eq!(http.urls(), ["https://lichess.org/api/user/drnykterstein"]);
    }

    #[test]
    fn reads_the_puzzle_rating() {
        let with = USER.replace(r#""perfs":{}"#, r#""perfs":{"puzzle":{"games":812,"rating":1873,"rd":64,"prog":12}}"#);
        let http = Arc::new(FakeHttp::new(200, &with));
        assert_eq!(Lichess::new(http).puzzle_perf("drnykterstein").unwrap(), Some(PuzzlePerf { rating: 1873.0, deviation: 64.0, games: 812 }));
        let http = Arc::new(FakeHttp::new(200, USER));
        assert_eq!(Lichess::new(http).puzzle_perf("drnykterstein").unwrap(), None);
    }

    #[test]
    fn closed_and_missing_accounts() {
        let closed = Arc::new(FakeHttp::new(200, r#"{"id":"gone","username":"Gone","disabled":true}"#));
        assert_eq!(Lichess::new(closed).verify_user("gone").unwrap_err(), AccountError::Closed);

        let missing = Arc::new(FakeHttp::new(404, r#"{"error":"Not found"}"#));
        assert_eq!(Lichess::new(missing).verify_user("nobody").unwrap_err(), AccountError::NotFound);

        let limited = Arc::new(FakeHttp::new(429, ""));
        assert_eq!(Lichess::new(limited).verify_user("someone").unwrap_err(), AccountError::RateLimited);
    }

    #[test]
    fn profile_url_falls_back_when_missing() {
        let http = Arc::new(FakeHttp::new(200, r#"{"id":"abc","username":"Abc"}"#));
        assert_eq!(Lichess::new(http).verify_user("abc").unwrap().profile_url, "https://lichess.org/@/Abc");
    }

    use luft_core::{adapter::HttpResponse, pgn};

    use crate::testing::FakeSink;

    const GAMES: &str = include_str!("../tests/fixtures/lichess-games.ndjson");
    const NOW: i64 = 1_796_126_400_000;

    fn state_of(sink: &FakeSink) -> State {
        serde_json::from_str(sink.last_state().unwrap()).unwrap()
    }

    #[test]
    fn converts_exported_games() {
        let http = Arc::new(FakeHttp::new(200, GAMES));
        let mut sink = FakeSink::at(NOW);
        Lichess::new(http.clone()).fetch_games("DrNykterstein", None, &mut sink).unwrap();
        let games = sink.games();
        assert_eq!(games.len(), 3, "aborted and crazyhouse games are skipped");
        assert!(sink.events.contains(&SyncEvent::Skipped { games: 2 }));
        assert_eq!(
            http.urls(),
            ["https://lichess.org/api/games/user/DrNykterstein?sort=dateAsc&clocks=true&evals=true&accuracy=true&opening=true&pgnInJson=true"],
            "first sync: everything, no correspondence pass"
        );

        let first = games[0];
        assert_eq!(first.source_id, "L07dBpjM");
        assert_eq!(first.url.as_deref(), Some("https://lichess.org/L07dBpjM/black"));
        assert_eq!((first.result, first.termination), (GameResult::BlackWins, Termination::Resignation));
        assert_eq!(first.user_color, Some(Side::Black));
        assert_eq!(first.black.rating_before, Some(3195));
        assert_eq!(first.black.rating_after, Some(3196));
        assert!(!first.black.rating_before_estimated);
        assert_eq!(first.white.name, "Opponent0");
        assert_eq!(first.time_class, Some(TimeClass::Blitz));
        assert_eq!(first.time_control.as_deref(), Some("180+0"));
        assert_eq!(first.source_accuracy_black, Some(98.0));
        assert_eq!(first.source_opening.as_deref(), Some("Polish Opening: King's Indian Variation"));
        assert_eq!(first.started_at, Some(1_795_636_441_790));

        assert_eq!(games[1].termination, Termination::Checkmate);
        let draw = games[2];
        assert_eq!((draw.result, draw.user_color), (GameResult::Draw, Some(Side::White)));
        assert_eq!(draw.white.rating_after, Some(3289 - 12));

        // PGN with clocks and Lichess's evaluations.
        let prepared = pgn::prepare(first.clone()).unwrap();
        assert_eq!(prepared.moves.len(), 80);
        assert_eq!(prepared.moves[0].clock_ms, Some(180_000));
        assert_eq!(prepared.moves[0].eval_cp, Some(-7));
        assert_eq!(prepared.opening.unwrap().name, "Polish Opening: King's Indian Variation");

        let state = state_of(&sink);
        assert_eq!(state, State { completed_until: Some(NOW), resume_since: None });
    }

    #[test]
    fn games_against_the_computer_without_a_clock() {
        let line = GAMES.lines().next().unwrap();
        let mut game: serde_json::Value = serde_json::from_str(line).unwrap();
        game["players"]["white"] = serde_json::json!({ "aiLevel": 1 });
        game["speed"] = "correspondence".into();
        game.as_object_mut().unwrap().remove("clock");
        game["rated"] = false.into();
        let http = Arc::new(FakeHttp::new(200, &game.to_string()));
        let mut sink = FakeSink::at(NOW);
        Lichess::new(http).fetch_games("DrNykterstein", None, &mut sink).unwrap();
        let g = sink.games()[0];
        assert!(g.vs_computer);

        // A bot account counts as a computer as well.
        let mut game: serde_json::Value = serde_json::from_str(line).unwrap();
        game["players"]["black"]["user"]["title"] = "BOT".into();
        let http = Arc::new(FakeHttp::new(200, &game.to_string()));
        let mut sink = FakeSink::at(NOW);
        Lichess::new(http).fetch_games("DrNykterstein", None, &mut sink).unwrap();
        assert!(sink.games()[0].vs_computer);
        assert_eq!(g.white.name, "Stockfish level 1");
        assert_eq!(g.time_control.as_deref(), Some("unlimited"));
        assert_eq!(g.time_class, None, "not daily: there is no clock at all");
    }

    #[test]
    fn later_syncs_overlap_and_check_correspondence() {
        let http = Arc::new(FakeHttp::new(200, ""));
        let mut sink = FakeSink::at(NOW);
        let previous = r#"{"completed_until":1796000000000}"#;
        Lichess::new(http.clone()).fetch_games("someone", Some(previous), &mut sink).unwrap();
        let urls = http.urls();
        assert_eq!(urls.len(), 2);
        assert!(urls[0].ends_with(&format!("&since={}", 1_796_000_000_000i64 - OVERLAP_MS)), "{}", urls[0]);
        assert!(
            urls[1].ends_with(&format!("&since={}&perfType=correspondence", 1_796_000_000_000i64 - CORRESPONDENCE_OVERLAP_MS)),
            "{}",
            urls[1]
        );
        assert_eq!(state_of(&sink).completed_until, Some(NOW));
    }

    #[test]
    fn interrupted_syncs_resume_where_they_stopped() {
        // 250 games: two full batches are stored, then the user cancels.
        let line = GAMES.lines().next().unwrap();
        let body: String = (0..250)
            .map(|i| line.replacen("\"createdAt\":1795636441790", &format!("\"createdAt\":{}", 1_000_000 + i), 1) + "\n")
            .collect();
        let http = Arc::new(FakeHttp::new(200, &body));
        let mut sink = FakeSink { cancel_after: Some(2), ..FakeSink::at(NOW) };
        let result = Lichess::new(http.clone()).fetch_games("DrNykterstein", None, &mut sink);
        assert_eq!(result, Err(FetchError::Cancelled));
        assert_eq!(sink.games().len(), 200);
        let state = state_of(&sink);
        assert_eq!(state.resume_since, Some(1_000_199), "newest stored game");
        assert_eq!(state.completed_until, None);

        let again = Arc::new(FakeHttp::new(200, ""));
        let mut sink = FakeSink::at(NOW);
        Lichess::new(again.clone()).fetch_games("DrNykterstein", Some(&serde_json::to_string(&state).unwrap()), &mut sink).unwrap();
        assert!(again.urls()[0].ends_with("&since=1356998400070"), "since is clamped to the API minimum: {}", again.urls()[0]);
    }

    #[test]
    fn rate_limit_and_errors() {
        let http = Arc::new(FakeHttp::sequence(vec![Ok(HttpResponse::new(429, "")), Ok(HttpResponse::new(200, GAMES))]));
        let mut sink = FakeSink::at(NOW);
        Lichess::new(http).fetch_games("DrNykterstein", None, &mut sink).unwrap();
        assert_eq!(sink.waits.len(), 1);
        assert_eq!(sink.games().len(), 3);

        let missing = Arc::new(FakeHttp::new(404, ""));
        assert_eq!(Lichess::new(missing).fetch_games("nobody", None, &mut FakeSink::at(NOW)), Err(FetchError::NotFound));
        // The export says 404 but the user exists: refused, not missing.
        let refused = Arc::new(FakeHttp::sequence(vec![
            Ok(HttpResponse::new(404, "<html>Page not found</html>")),
            Ok(HttpResponse::new(200, r#"{"id":"someone","username":"Someone"}"#)),
        ]));
        assert!(matches!(
            Lichess::new(refused).fetch_games("someone", None, &mut FakeSink::at(NOW)),
            Err(FetchError::Unexpected(msg)) if msg.contains("refused")
        ));
        let garbage = Arc::new(FakeHttp::new(200, "<html>"));
        assert!(matches!(
            Lichess::new(garbage).fetch_games("x1", None, &mut FakeSink::at(NOW)),
            Err(FetchError::Unexpected(_))
        ));
    }

    #[test]
    fn capabilities_and_game_url() {
        let lichess = Lichess::new(Arc::new(FakeHttp::new(200, "")));
        assert!(lichess.capabilities().login_for_private_data);
        assert_eq!(lichess.game_url("q7ZvsdUF"), "https://lichess.org/q7ZvsdUF");
    }
}
