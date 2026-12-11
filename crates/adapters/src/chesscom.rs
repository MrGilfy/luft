//! chess.com via the published-data API (PubAPI): read-only, no login.
//! Docs: <https://www.chess.com/news/view/published-data-api>

use std::{collections::BTreeMap, sync::Arc};

use luft_core::{
    Platform,
    adapter::{
        AccountError, Capabilities, FetchError, Http, PlatformAdapter, SyncEvent, SyncSink, VerifiedAccount,
        validate_username,
    },
    game::{GameResult, NewGame, Player as GamePlayer, Side, Source, Termination, TimeClass, TimeControl},
    pgn,
};
use serde::{Deserialize, Serialize};

const API: &str = "https://api.chess.com/pub";

pub struct Chesscom {
    http: Arc<dyn Http>,
}

impl Chesscom {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self { http }
    }

    /// The PubAPI expects usernames in lower case.
    pub fn player_url(username: &str) -> String {
        format!("{API}/player/{}", username.to_ascii_lowercase())
    }

    pub fn archives_url(username: &str) -> String {
        format!("{}/games/archives", Self::player_url(username))
    }
}

/// A month is fetched again until it was fetched this long after it ended: the archives are
/// refreshed with a delay (the docs say at most every 12 or 24 hours).
const MONTH_SETTLE_MS: i64 = 48 * 3600 * 1000;

/// Our sync state: per monthly archive (`YYYY/MM`), its ETag and whether it is complete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    #[serde(default)]
    months: BTreeMap<String, MonthState>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct MonthState {
    etag: Option<String>,
    fetched_at: i64,
    complete: bool,
}

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Month {
    games: Vec<ApiGame>,
}

/// One game of a monthly archive (only the fields we use).
#[derive(Deserialize)]
struct ApiGame {
    url: String,
    #[serde(default)]
    pgn: Option<String>,
    #[serde(default)]
    time_control: Option<String>,
    #[serde(default)]
    end_time: Option<i64>,
    #[serde(default)]
    rated: Option<bool>,
    #[serde(default)]
    accuracies: Option<Accuracies>,
    #[serde(default)]
    time_class: Option<String>,
    #[serde(default)]
    rules: Option<String>,
    white: ApiPlayer,
    black: ApiPlayer,
}

#[derive(Deserialize)]
struct Accuracies {
    white: Option<f64>,
    black: Option<f64>,
}

#[derive(Deserialize)]
struct ApiPlayer {
    username: String,
    #[serde(default)]
    rating: Option<i32>,
    result: String,
}

/// `YYYY/MM` from an archive URL `…/games/2026/10`; `None` for anything unexpected.
fn month_of(archive_url: &str) -> Option<String> {
    let rest = archive_url.strip_prefix(API)?;
    let mut parts = rest.rsplit('/');
    let (month, year) = (parts.next()?, parts.next()?);
    let valid = year.len() == 4
        && month.len() == 2
        && year.bytes().chain(month.bytes()).all(|b| b.is_ascii_digit())
        && (1..=12).contains(&month.parse::<u32>().ok()?);
    valid.then(|| format!("{year}/{month}"))
}

/// First millisecond after the month `YYYY/MM` (UTC).
fn month_end(month: &str) -> Option<i64> {
    let (year, month) = month.split_once('/')?;
    let (year, month): (i32, u32) = (year.parse().ok()?, month.parse().ok()?);
    let (y, m) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    pgn::timestamp(Some(&format!("{y:04}.{m:02}.01")), None)
}

/// A game of the archive in our model, or `None` if it is not imported (aborted, a variant
/// other than standard or Chess960, no PGN, unknown result).
fn convert(game: ApiGame, account: &str) -> Option<NewGame> {
    let rules = game.rules.as_deref().unwrap_or("chess");
    if rules != "chess" && rules != "chess960" {
        return None;
    }
    let (w, b) = (game.white.result.as_str(), game.black.result.as_str());
    if w == "aborted" || b == "aborted" {
        return None;
    }
    const DRAWS: [&str; 6] = ["agreed", "repetition", "stalemate", "insufficient", "50move", "timevsinsufficient"];
    let (result, code) = if w == "win" {
        (GameResult::WhiteWins, b)
    } else if b == "win" {
        (GameResult::BlackWins, w)
    } else if DRAWS.contains(&w) {
        (GameResult::Draw, w)
    } else {
        return None;
    };
    let termination = match code {
        "checkmated" => Termination::Checkmate,
        "resigned" => Termination::Resignation,
        "timeout" => Termination::Timeout,
        "abandoned" => Termination::Abandoned,
        "agreed" => Termination::Agreement,
        "repetition" => Termination::Repetition,
        "stalemate" => Termination::Stalemate,
        "insufficient" => Termination::InsufficientMaterial,
        "50move" => Termination::FiftyMoves,
        "timevsinsufficient" => Termination::TimeoutVsInsufficient,
        _ => Termination::Other,
    };
    let source_id = pgn::chesscom_id(&game.url)?;
    let pgn_text = game.pgn?;
    let mut g = NewGame::new(Source::Chesscom, source_id, pgn_text, result);
    g.account = Some(account.to_owned());
    g.url = Some(game.url);
    g.rated = game.rated;
    g.time_control = game.time_control.clone();
    g.clock = game.time_control.as_deref().map(TimeControl::parse).unwrap_or_default();
    g.time_class = match game.time_class.as_deref() {
        Some("bullet") => Some(TimeClass::Bullet),
        Some("blitz") => Some(TimeClass::Blitz),
        Some("rapid") => Some(TimeClass::Rapid),
        Some("daily") => Some(TimeClass::Daily),
        _ => g.clock.time_class(),
    };
    // Post-game ratings only; the store derives the pre-game ones.
    g.white = GamePlayer { name: game.white.username, rating_after: game.white.rating, ..GamePlayer::default() };
    g.black = GamePlayer { name: game.black.username, rating_after: game.black.rating, ..GamePlayer::default() };
    g.user_color = if g.white.name.eq_ignore_ascii_case(account) {
        Some(Side::White)
    } else if g.black.name.eq_ignore_ascii_case(account) {
        Some(Side::Black)
    } else {
        None
    };
    g.termination = termination;
    g.source_eco = pgn::header(&g.pgn, "ECO").map(str::to_owned);
    g.started_at = pgn::timestamp(pgn::header(&g.pgn, "UTCDate"), pgn::header(&g.pgn, "UTCTime"));
    g.ended_at = game.end_time.map(|t| t * 1000);
    g.source_accuracy_white = game.accuracies.as_ref().and_then(|a| a.white);
    g.source_accuracy_black = game.accuracies.as_ref().and_then(|a| a.black);
    Some(g)
}

/// The fields of `/pub/player/{username}` we need.
#[derive(Deserialize)]
struct Player {
    username: String,
    /// Profile page; its last segment keeps the user's own capitalization.
    url: String,
    #[serde(default)]
    status: String,
}

impl PlatformAdapter for Chesscom {
    fn platform(&self) -> Platform {
        Platform::Chesscom
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities { login_for_private_data: false }
    }

    fn verify_user(&self, username: &str) -> Result<VerifiedAccount, AccountError> {
        let name = validate_username(username)?;
        let response = self
            .http
            .get(&Self::player_url(name), "application/json")
            .map_err(AccountError::Network)?;
        crate::check_status(&response)?;
        let player: Player =
            serde_json::from_str(&response.body).map_err(|e| AccountError::Unexpected(e.to_string()))?;
        // "closed", "closed:fair_play_violations", ...
        if player.status.starts_with("closed") {
            return Err(AccountError::Closed);
        }
        let display = player
            .url
            .rsplit('/')
            .next()
            .filter(|segment| segment.eq_ignore_ascii_case(&player.username))
            .unwrap_or(&player.username)
            .to_owned();
        Ok(VerifiedAccount { platform: Platform::Chesscom, username: display, profile_url: player.url })
    }

    fn game_url(&self, game_id: &str) -> String {
        format!("https://www.chess.com/game/{game_id}")
    }

    fn fetch_games(&self, username: &str, state: Option<&str>, sink: &mut dyn SyncSink) -> Result<(), FetchError> {
        let name = validate_username(username).map_err(|_| FetchError::NotFound)?;
        let mut state: State = state.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();

        let archives_url = Self::archives_url(name);
        let (status, response) =
            crate::with_rate_limit(sink, |_| self.request(&archives_url, None).map(|r| (r.status, r)))?;
        match status {
            200 => {}
            404 | 410 => return Err(FetchError::NotFound),
            other => return Err(FetchError::Unexpected(format!("HTTP {other}"))),
        }
        let archives: Archives =
            serde_json::from_str(&response.body).map_err(|e| FetchError::Unexpected(e.to_string()))?;
        let pending: Vec<(String, String)> = archives
            .archives
            .into_iter()
            .filter_map(|url| month_of(&url).map(|month| (month, url)))
            .filter(|(month, _)| !state.months.get(month).is_some_and(|m| m.complete))
            .collect();

        let total = pending.len() as u32;
        for (done, (month, url)) in pending.into_iter().enumerate() {
            if sink.cancelled() {
                return Err(FetchError::Cancelled);
            }
            sink.event(SyncEvent::Step { done: done as u32, total, label: month.clone() });
            let etag = state.months.get(&month).and_then(|m| m.etag.clone());
            let (status, response) =
                crate::with_rate_limit(sink, |_| self.request(&url, etag.as_deref()).map(|r| (r.status, r)))?;
            let now = sink.now_ms();
            let complete = month_end(&month).is_some_and(|end| now >= end + MONTH_SETTLE_MS);
            let games = match status {
                304 => Vec::new(),
                200 => {
                    let parsed: Month =
                        serde_json::from_str(&response.body).map_err(|e| FetchError::Unexpected(e.to_string()))?;
                    let all = parsed.games.len();
                    let games: Vec<NewGame> = parsed.games.into_iter().filter_map(|g| convert(g, name)).collect();
                    if games.len() < all {
                        sink.event(SyncEvent::Skipped { games: (all - games.len()) as u32 });
                    }
                    games
                }
                // A month that vanished has nothing to import.
                404 | 410 => Vec::new(),
                other => return Err(FetchError::Unexpected(format!("HTTP {other}"))),
            };
            let etag = if status == 200 { response.etag } else { etag };
            state.months.insert(month, MonthState { etag, fetched_at: now, complete });
            let text = serde_json::to_string(&state).map_err(|e| FetchError::Unexpected(e.to_string()))?;
            sink.store(games, &text).map_err(FetchError::Store)?;
        }
        Ok(())
    }
}

impl Chesscom {
    fn request(&self, url: &str, etag: Option<&str>) -> Result<luft_core::adapter::HttpResponse, FetchError> {
        self.http.get_conditional(url, "application/json", etag).map_err(FetchError::Network)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeHttp;

    const HIKARU: &str = r#"{"avatar":"https://images.chesscomfiles.com/x.png","player_id":15448422,
        "@id":"https://api.chess.com/pub/player/hikaru","url":"https://www.chess.com/member/Hikaru",
        "name":"Hikaru Nakamura","username":"hikaru","followers":1,"country":"https://api.chess.com/pub/country/US",
        "last_online":1,"joined":1,"status":"premium","is_streamer":true,"verified":false,"league":"Legend"}"#;

    fn adapter(http: &Arc<FakeHttp>) -> Chesscom {
        Chesscom::new(http.clone())
    }

    #[test]
    fn verifies_and_keeps_the_profile_spelling() {
        let http = Arc::new(FakeHttp::new(200, HIKARU));
        let account = adapter(&http).verify_user(" HiKaRu ").unwrap();
        assert_eq!(account.username, "Hikaru");
        assert_eq!(account.profile_url, "https://www.chess.com/member/Hikaru");
        assert_eq!(http.urls(), ["https://api.chess.com/pub/player/hikaru"]);
        assert_eq!(http.requests.lock().unwrap()[0].1, "application/json");
    }

    #[test]
    fn maps_errors() {
        let not_found = Arc::new(FakeHttp::new(404, r#"{"code":0,"message":"User \"x\" not found."}"#));
        assert_eq!(adapter(&not_found).verify_user("nobody_here").unwrap_err(), AccountError::NotFound);

        let limited = Arc::new(FakeHttp::new(429, ""));
        assert_eq!(adapter(&limited).verify_user("someone").unwrap_err(), AccountError::RateLimited);

        let offline = Arc::new(FakeHttp::with(Err("dns".into())));
        assert_eq!(adapter(&offline).verify_user("someone").unwrap_err(), AccountError::Network("dns".into()));

        let closed = Arc::new(FakeHttp::new(200, &HIKARU.replace("premium", "closed:fair_play_violations")));
        assert_eq!(adapter(&closed).verify_user("hikaru").unwrap_err(), AccountError::Closed);

        let garbage = Arc::new(FakeHttp::new(200, "<html>"));
        assert!(matches!(adapter(&garbage).verify_user("hikaru"), Err(AccountError::Unexpected(_))));
    }

    #[test]
    fn invalid_names_are_never_requested() {
        let http = Arc::new(FakeHttp::new(200, HIKARU));
        assert_eq!(adapter(&http).verify_user("a/b").unwrap_err(), AccountError::InvalidName);
        assert!(http.urls().is_empty());
    }

    #[test]
    fn game_url() {
        let http = Arc::new(FakeHttp::new(200, ""));
        assert_eq!(adapter(&http).game_url("live/123456"), "https://www.chess.com/game/live/123456");
    }

    use luft_core::adapter::HttpResponse;

    use crate::testing::FakeSink;

    const MONTH: &str = include_str!("../tests/fixtures/chesscom-month.json");
    /// 2026-12-01 12:00 UTC.
    const NOW: i64 = 1_796_126_400_000;

    fn archives(months: &[&str]) -> String {
        let urls: Vec<String> =
            months.iter().map(|m| format!("\"https://api.chess.com/pub/player/hikaru/games/{m}\"")).collect();
        format!("{{\"archives\":[{}]}}", urls.join(","))
    }

    fn ok(body: &str, etag: Option<&str>) -> Result<HttpResponse, String> {
        Ok(HttpResponse { status: 200, body: body.to_owned(), etag: etag.map(str::to_owned) })
    }

    #[test]
    fn converts_archive_games() {
        let http = Arc::new(FakeHttp::sequence(vec![ok(&archives(&["2026/10"]), None), ok(MONTH, Some("W/\"e1\""))]));
        let mut sink = FakeSink::at(NOW);
        adapter(&http).fetch_games("Hikaru", None, &mut sink).unwrap();
        let games = sink.games();
        assert_eq!(games.len(), 2, "aborted and crazyhouse games are skipped");
        assert!(sink.events.contains(&SyncEvent::Skipped { games: 2 }));

        let draw = games[0];
        assert_eq!(draw.result, GameResult::Draw);
        assert_eq!(draw.termination, Termination::Repetition);
        assert_eq!(draw.user_color, Some(Side::Black));
        assert_eq!(draw.account.as_deref(), Some("Hikaru"));

        let win = games[1];
        assert_eq!(win.source_id, "live/186299800014");
        assert_eq!(win.url.as_deref(), Some("https://www.chess.com/game/live/186299800014"));
        assert_eq!((win.result, win.termination), (GameResult::WhiteWins, Termination::Timeout));
        assert_eq!(win.user_color, Some(Side::White));
        assert_eq!(win.white.rating_after, Some(3453));
        assert_eq!(win.white.rating_before, None, "derived later by the store");
        assert_eq!(win.time_class, Some(TimeClass::Blitz));
        assert_eq!(win.rated, Some(true));
        assert_eq!(win.started_at, Some(1_793_475_176_000));
        assert_eq!(win.ended_at, Some(1_793_475_560_000));
        assert_eq!(win.source_accuracy_white, Some(83.37));
        assert_eq!(win.source_eco.as_deref(), Some("B51"));
        // The PGN parses and the moves are legal.
        let prepared = pgn::prepare((*win).clone()).unwrap();
        assert!(prepared.moves.len() > 100);
        assert!(prepared.moves[0].clock_ms.is_some());
    }

    #[test]
    fn months_use_etags_and_complete_months_are_not_fetched_again() {
        // Previous state: October fetched on 2 Nov (too early to be final), November in progress.
        let state = r#"{"months":{"2026/09":{"etag":"a","fetched_at":1,"complete":true},
            "2026/10":{"etag":"W/\"old\"","fetched_at":1793664000000,"complete":false},
            "2026/11":{"etag":"n","fetched_at":1796000000000,"complete":false}}}"#;
        let http = Arc::new(FakeHttp::sequence(vec![
            ok(&archives(&["2026/09", "2026/10", "2026/11", "2026/12"]), None),
            Ok(HttpResponse { status: 304, body: String::new(), etag: None }),
            ok(MONTH, Some("W/\"nov2\"")),
            ok("{\"games\":[]}", Some("W/\"dec\"")),
        ]));
        let mut sink = FakeSink::at(NOW);
        adapter(&http).fetch_games("hikaru", Some(state), &mut sink).unwrap();

        let requests = http.requests.lock().unwrap().clone();
        let urls: Vec<&str> = requests.iter().map(|(u, _, _)| u.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://api.chess.com/pub/player/hikaru/games/archives",
                "https://api.chess.com/pub/player/hikaru/games/2026/10",
                "https://api.chess.com/pub/player/hikaru/games/2026/11",
                "https://api.chess.com/pub/player/hikaru/games/2026/12",
            ],
            "September is complete and skipped"
        );
        assert_eq!(requests[1].2.as_deref(), Some("W/\"old\""), "conditional request with the stored ETag");
        assert_eq!(sink.batches.len(), 3, "one batch per month, also for a 304");
        assert!(sink.batches[0].0.is_empty());

        let final_state: State = serde_json::from_str(sink.last_state().unwrap()).unwrap();
        let oct = &final_state.months["2026/10"];
        assert!(oct.complete, "fetched more than 48 h after the month ended");
        assert_eq!(oct.etag.as_deref(), Some("W/\"old\""), "a 304 keeps the ETag");
        let nov = &final_state.months["2026/11"];
        assert!(!nov.complete, "November ended only 12 hours ago");
        assert_eq!(nov.etag.as_deref(), Some("W/\"nov2\""));
        assert!(!final_state.months["2026/12"].complete);
        assert_eq!(
            sink.events.iter().filter(|e| matches!(e, SyncEvent::Step { .. })).count(),
            3,
            "progress per pending month"
        );
    }

    #[test]
    fn rate_limit_pauses_then_retries_once() {
        let limited = Ok(HttpResponse::new(429, ""));
        let http = Arc::new(FakeHttp::sequence(vec![limited.clone(), ok(&archives(&[]), None)]));
        let mut sink = FakeSink::at(NOW);
        adapter(&http).fetch_games("hikaru", None, &mut sink).unwrap();
        assert_eq!(sink.waits, [luft_core::adapter::RATE_LIMIT_PAUSE]);
        assert_eq!(sink.events, [SyncEvent::Paused { seconds: 60 }]);

        let always = Arc::new(FakeHttp::sequence(vec![limited]));
        let mut sink = FakeSink::at(NOW);
        assert_eq!(adapter(&always).fetch_games("hikaru", None, &mut sink), Err(FetchError::RateLimited));
        assert_eq!(always.urls().len(), 2, "exactly one retry");
    }

    #[test]
    fn cancelling_stops_between_months() {
        let http = Arc::new(FakeHttp::sequence(vec![ok(&archives(&["2026/10", "2026/11"]), None), ok(MONTH, None)]));
        let mut sink = FakeSink { cancel_after: Some(1), ..FakeSink::at(NOW) };
        assert_eq!(adapter(&http).fetch_games("hikaru", None, &mut sink), Err(FetchError::Cancelled));
        assert_eq!(sink.batches.len(), 1, "the finished month is saved");
        assert_eq!(http.urls().len(), 2);
    }

    #[test]
    fn unknown_users_and_bad_archive_urls() {
        let http = Arc::new(FakeHttp::new(404, "{}"));
        assert_eq!(adapter(&http).fetch_games("nobody", None, &mut FakeSink::at(NOW)), Err(FetchError::NotFound));
        assert_eq!(month_of("https://api.chess.com/pub/player/x/games/2026/13"), None);
        assert_eq!(month_of("https://evil.example/pub/player/x/games/2026/10"), None);
        assert_eq!(month_of("https://api.chess.com/pub/player/x/games/2026/02").as_deref(), Some("2026/02"));
        assert_eq!(month_end("2026/12"), pgn::timestamp(Some("2027.01.01"), None));
    }
}
