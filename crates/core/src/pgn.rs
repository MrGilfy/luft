//! PGN: splitting files into games, parsing and checking moves, and turning games from files
//! into [`NewGame`]s.
//!
//! Every move is replayed with `shakmaty`, so only legal games are stored. Clock (`[%clk]`) and
//! evaluation (`[%eval]`) comments are read; other comments and variations are kept in the
//! stored PGN text but not interpreted.

use std::{
    io::{self, BufRead},
    ops::ControlFlow,
};

use pgn_reader::{KnownOutcome, Outcome as PgnOutcome, RawComment, RawTag, Reader, SanPlus, Skip, Visitor};
use shakmaty::{
    CastlingMode, Chess, Color, EnPassantMode, Position,
    fen::Fen,
    zobrist::Zobrist64,
};

use crate::{
    game::{
        DatePrecision, GameResult, MoveRecord, NewGame, Player, PreparedGame, Side, Source, Termination, TimeControl,
        Variant,
    },
    opening,
};

/// Longest game we accept (half-moves). Real games stay far below; this bounds broken input.
pub const MAX_PLIES: usize = 2000;
/// Longest single game text read from a file.
pub const MAX_GAME_BYTES: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PgnError {
    #[error("no moves and no result")]
    Empty,
    #[error("unsupported variant: {0}")]
    UnsupportedVariant(String),
    #[error("invalid FEN: {0}")]
    InvalidFen(String),
    #[error("illegal move {san} at half-move {ply}")]
    IllegalMove { ply: usize, san: String },
    #[error("the game is not finished")]
    Unfinished,
    #[error("the game is too long")]
    TooLong,
    #[error("could not read the PGN: {0}")]
    Syntax(String),
}

/// One game's tags in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags(pub Vec<(String, String)>);

impl Tags {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty() && *v != "?" && *v != "-")
    }
}

/// A parsed and checked game.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedPgn {
    pub tags: Tags,
    pub variant: Variant,
    /// Starting position if it is not the standard one.
    pub initial_fen: Option<String>,
    pub moves: Vec<MoveRecord>,
    /// From the movetext's termination marker, else the `Result` tag.
    pub result: Option<GameResult>,
    /// Final position facts, used to name the termination when the source does not.
    pub ends_in_checkmate: bool,
    pub ends_in_stalemate: bool,
    pub ends_insufficient: bool,
}

/// Parses one game. Moves are checked; the first illegal move is an error.
pub fn parse(text: &str) -> Result<ParsedPgn, PgnError> {
    let mut reader = Reader::new(text.as_bytes());
    let mut visitor = Checker;
    match reader.read_game(&mut visitor) {
        Ok(Some(result)) => result,
        Ok(None) => Err(PgnError::Empty),
        Err(err) => Err(PgnError::Syntax(err.to_string())),
    }
}

/// Checks a game's moves and finds its opening. The variant, start position and missing
/// termination details are taken from the PGN.
pub fn prepare(mut game: NewGame) -> Result<PreparedGame, PgnError> {
    let parsed = parse(&game.pgn)?;
    if parsed.moves.is_empty() && parsed.result.is_none() {
        return Err(PgnError::Empty);
    }
    game.variant = parsed.variant;
    game.initial_fen = parsed.initial_fen.clone();
    if matches!(game.termination, Termination::Other | Termination::Draw) {
        if parsed.ends_in_checkmate {
            game.termination = Termination::Checkmate;
        } else if parsed.ends_in_stalemate {
            game.termination = Termination::Stalemate;
        } else if parsed.ends_insufficient && game.result == GameResult::Draw {
            game.termination = Termination::InsufficientMaterial;
        }
    }
    let opening = if game.variant == Variant::Standard { opening::detect(&parsed.moves) } else { None };
    Ok(PreparedGame { game, moves: parsed.moves, opening })
}

struct Checker;

struct Movetext {
    pos: Chess,
    mode: CastlingMode,
    variant: Variant,
    initial_fen: Option<String>,
    tags: Tags,
    moves: Vec<MoveRecord>,
    outcome: Option<GameResult>,
}

impl Visitor for Checker {
    type Tags = Tags;
    type Movetext = Movetext;
    type Output = Result<ParsedPgn, PgnError>;

    fn begin_tags(&mut self) -> ControlFlow<Self::Output, Self::Tags> {
        ControlFlow::Continue(Tags::default())
    }

    fn tag(&mut self, tags: &mut Self::Tags, name: &[u8], value: RawTag<'_>) -> ControlFlow<Self::Output> {
        tags.0.push((String::from_utf8_lossy(name).into_owned(), value.decode_utf8_lossy().trim().to_owned()));
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Self::Tags) -> ControlFlow<Self::Output, Self::Movetext> {
        let variant_tag = tags.get("Variant").unwrap_or("Standard").to_ascii_lowercase();
        let chess960 = match variant_tag.as_str() {
            "standard" | "from position" | "fromposition" | "normal" => false,
            "chess960" | "chess 960" | "fischerandom" | "fischer random" | "960" => true,
            other => return ControlFlow::Break(Err(PgnError::UnsupportedVariant(other.to_owned()))),
        };
        let (pos, mode, initial_fen) = match tags.get("FEN") {
            None if chess960 => return ControlFlow::Break(Err(PgnError::InvalidFen("missing".into()))),
            None => (Chess::default(), CastlingMode::Standard, None),
            Some(fen_text) => match start_position(fen_text, chess960) {
                Ok((pos, mode)) => {
                    let standard_start = !chess960 && pos == Chess::default();
                    (pos, mode, (!standard_start).then(|| fen_text.to_owned()))
                }
                Err(err) => return ControlFlow::Break(Err(err)),
            },
        };
        let variant = match (chess960, &initial_fen) {
            (true, _) => Variant::Chess960,
            (false, Some(_)) => Variant::FromPosition,
            (false, None) => Variant::Standard,
        };
        ControlFlow::Continue(Movetext { pos, mode, variant, initial_fen, tags, moves: Vec::new(), outcome: None })
    }

    fn san(&mut self, movetext: &mut Self::Movetext, san_plus: SanPlus) -> ControlFlow<Self::Output> {
        if movetext.moves.len() >= MAX_PLIES {
            return ControlFlow::Break(Err(PgnError::TooLong));
        }
        let m = match san_plus.san.to_move(&movetext.pos) {
            Ok(m) => m,
            Err(_) => {
                return ControlFlow::Break(Err(PgnError::IllegalMove {
                    ply: movetext.moves.len() + 1,
                    san: san_plus.to_string(),
                }));
            }
        };
        let uci = m.to_uci(movetext.mode).to_string();
        let san = SanPlus::from_move_and_play_unchecked(&mut movetext.pos, m).to_string();
        let position_key = movetext.pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0;
        movetext.moves.push(MoveRecord { san, uci, position_key, clock_ms: None, eval_cp: None, eval_mate: None });
        ControlFlow::Continue(())
    }

    fn comment(&mut self, movetext: &mut Self::Movetext, comment: RawComment<'_>) -> ControlFlow<Self::Output> {
        if let Some(last) = movetext.moves.last_mut() {
            let text = String::from_utf8_lossy(comment.as_bytes());
            if let Some(clock) = command(&text, "clk").and_then(parse_clock) {
                last.clock_ms = Some(clock);
            }
            if let Some((cp, mate)) = command(&text, "eval").and_then(parse_eval) {
                last.eval_cp = cp;
                last.eval_mate = mate;
            }
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, _movetext: &mut Self::Movetext) -> ControlFlow<Self::Output, Skip> {
        ControlFlow::Continue(Skip(true))
    }

    fn outcome(&mut self, movetext: &mut Self::Movetext, outcome: PgnOutcome) -> ControlFlow<Self::Output> {
        movetext.outcome = match outcome {
            PgnOutcome::Known(KnownOutcome::Decisive { winner: Color::White }) => Some(GameResult::WhiteWins),
            PgnOutcome::Known(KnownOutcome::Decisive { winner: Color::Black }) => Some(GameResult::BlackWins),
            PgnOutcome::Known(KnownOutcome::Draw) => Some(GameResult::Draw),
            PgnOutcome::Unknown => None,
        };
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, movetext: Self::Movetext) -> Self::Output {
        let result = movetext.outcome.or_else(|| movetext.tags.get("Result").and_then(GameResult::from_pgn));
        Ok(ParsedPgn {
            ends_in_checkmate: movetext.pos.is_checkmate(),
            ends_in_stalemate: movetext.pos.is_stalemate(),
            ends_insufficient: movetext.pos.is_insufficient_material(),
            tags: movetext.tags,
            variant: movetext.variant,
            initial_fen: movetext.initial_fen,
            moves: movetext.moves,
            result,
        })
    }
}

fn start_position(fen_text: &str, chess960: bool) -> Result<(Chess, CastlingMode), PgnError> {
    let fen = Fen::from_ascii(fen_text.as_bytes()).map_err(|e| PgnError::InvalidFen(e.to_string()))?;
    let modes: &[CastlingMode] =
        if chess960 { &[CastlingMode::Chess960] } else { &[CastlingMode::Standard, CastlingMode::Chess960] };
    let mut last_error = String::new();
    for &mode in modes {
        match fen.clone().into_position::<Chess>(mode) {
            Ok(pos) => return Ok((pos, mode)),
            Err(err) => last_error = err.to_string(),
        }
    }
    Err(PgnError::InvalidFen(last_error))
}

/// The argument of `[%name …]` inside a comment.
fn command<'a>(comment: &'a str, name: &str) -> Option<&'a str> {
    let start = comment.find(&format!("[%{name} "))? + name.len() + 3;
    let rest = &comment[start..];
    Some(rest[..rest.find(']')?].trim())
}

/// `h:mm:ss` or `h:mm:ss.f` to milliseconds.
fn parse_clock(text: &str) -> Option<u32> {
    let mut parts = text.split(':');
    let (h, m, s) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let seconds: f64 = s.parse().ok()?;
    let total = h.parse::<f64>().ok()? * 3600.0 + m.parse::<f64>().ok()? * 60.0 + seconds;
    (0.0..1.0e7).contains(&total).then(|| (total * 1000.0).round() as u32)
}

/// `0.17`, `-1.5,20` (with depth) or `#-3` to centipawns or mate distance, white's view.
fn parse_eval(text: &str) -> Option<(Option<i32>, Option<i32>)> {
    let value = text.split(',').next()?.trim();
    if let Some(mate) = value.strip_prefix('#') {
        return Some((None, Some(mate.parse().ok()?)));
    }
    let pawns: f64 = value.parse().ok()?;
    pawns.is_finite().then(|| (Some((pawns * 100.0).round() as i32), None))
}

/// Splits a PGN file into the text of its games without loading the whole file. A game
/// starts at a tag line (`[Name "value"]` at the start of a line) that follows movetext.
/// `on_game` gets the 1-based game number and the game's text.
pub fn split_games(
    mut input: impl BufRead,
    mut on_game: impl FnMut(usize, String) -> ControlFlow<()>,
) -> io::Result<()> {
    let mut current = String::new();
    let mut in_movetext = false;
    let mut index = 0;
    let mut line = String::new();
    loop {
        line.clear();
        let read = read_line_lossy(&mut input, &mut line)?;
        let is_tag = is_tag_line(&line);
        if read == 0 || (is_tag && in_movetext) {
            if !current.trim().is_empty() {
                index += 1;
                if on_game(index, std::mem::take(&mut current)).is_break() {
                    return Ok(());
                }
            }
            current.clear();
            in_movetext = false;
            if read == 0 {
                return Ok(());
            }
        }
        if !is_tag && !line.trim().is_empty() {
            in_movetext = true;
        }
        if current.len() + line.len() <= MAX_GAME_BYTES {
            current.push_str(&line);
        }
    }
}

/// `read_line` that accepts files in Latin-1 or with stray invalid bytes.
fn read_line_lossy(input: &mut impl BufRead, line: &mut String) -> io::Result<usize> {
    let mut bytes = Vec::new();
    let read = input.read_until(b'\n', &mut bytes)?;
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(err) => err.into_bytes().iter().map(|&b| b as char).collect(),
    };
    line.push_str(text.trim_start_matches('\u{feff}'));
    Ok(read)
}

/// True if `fen` is a legal position (standard or Chess960 castling rights).
pub fn is_valid_fen(fen: &str) -> bool {
    fen.len() <= 100 && start_position(fen, false).is_ok()
}

/// The value of one tag from the header of a PGN text, without parsing the moves.
pub fn header<'a>(pgn: &'a str, name: &str) -> Option<&'a str> {
    pgn.lines().map(str::trim).take_while(|l| l.is_empty() || l.starts_with('[')).find_map(|line| {
        let rest = line.strip_prefix('[')?.strip_prefix(name)?.trim_start();
        let value = rest.strip_prefix('"')?;
        Some(&value[..value.rfind('"')?])
    })
}

fn is_tag_line(line: &str) -> bool {
    let Some(rest) = line.trim_start().strip_prefix('[') else { return false };
    let name_len = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
    name_len > 0 && rest[name_len..].trim_start().starts_with('"')
}

/// Builds a [`NewGame`] from a game in a PGN file. Games whose `Link`, `Site` or `GameId` tag
/// points to chess.com or Lichess get that platform's ID, so a later API sync does not import
/// them a second time. Only finished games (with a result) are accepted.
pub fn game_from_file(text: String, parsed: &ParsedPgn) -> Result<NewGame, PgnError> {
    let tags = &parsed.tags;
    let result = parsed.result.ok_or(PgnError::Unfinished)?;
    let (source, source_id, url) = match platform_link(tags) {
        Some(link) => link,
        None => (Source::Pgn, content_hash(tags, &parsed.moves), None),
    };
    let mut game = NewGame::new(source, source_id, text, result);
    game.url = url;
    game.variant = parsed.variant;
    game.initial_fen = parsed.initial_fen.clone();
    game.time_control = tags.get("TimeControl").map(str::to_owned);
    game.clock = game.time_control.as_deref().map(TimeControl::parse).unwrap_or_default();
    game.time_class = game.clock.time_class();
    game.rated = tags.get("Event").map(|e| e.to_ascii_lowercase()).and_then(|e| {
        if e.contains("casual") || e.contains("unrated") {
            Some(false)
        } else if e.contains("rated") {
            Some(true)
        } else {
            None
        }
    });
    let elo = |name: &str| tags.get(name).and_then(|v| v.parse::<i32>().ok()).filter(|r| *r > 0);
    let (white_elo, black_elo) = (elo("WhiteElo"), elo("BlackElo"));
    game.white = Player { name: tags.get("White").unwrap_or("?").to_owned(), ..Player::default() };
    game.black = Player { name: tags.get("Black").unwrap_or("?").to_owned(), ..Player::default() };
    // Bot accounts carry the title BOT (Lichess exports); keeps a computer opponent apart.
    game.vs_computer |= ["WhiteTitle", "BlackTitle"].iter().any(|t| tags.get(t) == Some("BOT"));
    if source == Source::Chesscom {
        // chess.com writes post-game ratings; the pre-game rating is derived after storing.
        game.white.rating_after = white_elo;
        game.black.rating_after = black_elo;
    } else {
        game.white.rating_before = white_elo;
        game.black.rating_before = black_elo;
        let diff = |name: &str| tags.get(name).and_then(|v| v.trim_start_matches('+').parse::<i32>().ok());
        game.white.rating_after = white_elo.zip(diff("WhiteRatingDiff")).map(|(r, d)| r + d);
        game.black.rating_after = black_elo.zip(diff("BlackRatingDiff")).map(|(r, d)| r + d);
    }
    game.termination = termination_from_tag(tags.get("Termination"), result);
    game.source_eco = tags.get("ECO").map(str::to_owned);
    game.source_opening = tags.get("Opening").map(str::to_owned);
    if let Some((start, precision)) = start_of(|name| tags.get(name).map(str::to_owned)) {
        game.started_at = Some(start);
        game.date_precision = precision;
    }
    game.ended_at = timestamp(tags.get("EndDate"), tags.get("EndTime"));
    Ok(game)
}

/// Platform, ID and page of a game from its tags, if it links to chess.com or Lichess.
pub fn platform_link(tags: &Tags) -> Option<(Source, String, Option<String>)> {
    for name in ["Link", "Site"] {
        let Some(value) = tags.get(name) else { continue };
        if let Some(id) = chesscom_id(value) {
            return Some((Source::Chesscom, id.clone(), Some(format!("https://www.chess.com/game/{id}"))));
        }
        if let Some(id) = lichess_id(value) {
            return Some((Source::Lichess, id.clone(), Some(format!("https://lichess.org/{id}"))));
        }
    }
    None
}

/// `live/<n>` or `daily/<n>` from `chess.com/game/live/<n>` (also the older `/live/game/<n>`).
pub fn chesscom_id(url: &str) -> Option<String> {
    let rest = &url[url.find("chess.com/")? + "chess.com/".len()..];
    let parts: Vec<&str> = rest.split(['/', '?', '#']).collect();
    let (kind, number) = match parts.as_slice() {
        ["game", kind, number, ..] | [kind, "game", number, ..] => (*kind, *number),
        _ => return None,
    };
    ((kind == "live" || kind == "daily") && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{kind}/{number}"))
}

/// The 8-character game ID from `lichess.org/<id>`, `lichess.org/<id>/black` or
/// `lichess.org/game/<id>` (full 12-character IDs are cut to the game part).
pub fn lichess_id(url: &str) -> Option<String> {
    let rest = &url[url.find("lichess.org/")? + "lichess.org/".len()..];
    let mut parts = rest.split(['/', '?', '#']);
    let mut first = parts.next()?;
    if first == "game" {
        first = parts.next()?;
    }
    (first.len() >= 8 && first.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| first[..8].to_owned())
}

/// Stable 128-bit ID of a game from a file without a platform link: players, date, result
/// and moves. The same game imported twice gets the same ID.
fn content_hash(tags: &Tags, moves: &[MoveRecord]) -> String {
    let mut text = String::new();
    for name in ["White", "Black", "Date", "UTCDate", "UTCTime", "Round", "Event", "FEN", "Result"] {
        text.push_str(tags.get(name).unwrap_or(""));
        text.push('\u{1f}');
    }
    for m in moves {
        text.push_str(&m.uci);
        text.push(' ');
    }
    let hash = |seed: u64| {
        text.bytes().fold(seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
    };
    format!("{:016x}{:016x}", hash(0xcbf2_9ce4_8422_2325), hash(0x6c62_272e_07bb_0142))
}

/// Termination tag texts of Lichess (`Normal`, `Time forfeit`, …) and chess.com
/// (`X won by resignation`, `Game drawn by repetition`, …).
pub fn termination_from_tag(tag: Option<&str>, result: GameResult) -> Termination {
    let Some(text) = tag.map(str::to_ascii_lowercase) else {
        return if result == GameResult::Draw { Termination::Draw } else { Termination::Other };
    };
    let has = |s: &str| text.contains(s);
    if has("insufficient") && (has("time") || has("timeout")) {
        Termination::TimeoutVsInsufficient
    } else if has("checkmate") {
        Termination::Checkmate
    } else if has("resignation") || has("resigned") {
        Termination::Resignation
    } else if has("abandon") {
        Termination::Abandoned
    } else if has("on time") || has("time forfeit") || has("timeout") {
        Termination::Timeout
    } else if has("agreement") || has("agreed") {
        Termination::Agreement
    } else if has("repetition") {
        Termination::Repetition
    } else if has("stalemate") {
        Termination::Stalemate
    } else if has("insufficient") {
        Termination::InsufficientMaterial
    } else if has("50") || has("fifty") {
        Termination::FiftyMoves
    } else if result == GameResult::Draw {
        Termination::Draw
    } else {
        Termination::Other
    }
}

/// `YYYY.MM.DD` (and optional `HH:MM:SS`, UTC) to milliseconds since the epoch. Only for
/// complete dates; see [`partial_date`] for PGN dates like `1858.??.??`.
pub fn timestamp(date: Option<&str>, time: Option<&str>) -> Option<i64> {
    partial_date(date, time).filter(|(_, p)| matches!(p, DatePrecision::Time | DatePrecision::Day)).map(|(t, _)| t)
}

/// A PGN date that may be incomplete (`1858.??.??`, `1924.03.??`), as the first moment of
/// the known period and how exact it is. The year is required; a time of day only counts
/// with a complete date.
pub fn partial_date(date: Option<&str>, time: Option<&str>) -> Option<(i64, DatePrecision)> {
    let mut d = date?.trim().split(['.', '-', '/']);
    let year_text = d.next()?;
    if year_text.len() != 4 || !year_text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i64 = year_text.parse().ok()?;
    if !(1000..=9999).contains(&year) {
        return None;
    }
    let month = d.next().and_then(|m| m.parse::<u32>().ok()).filter(|m| (1..=12).contains(m));
    let day = month.and(d.next().and_then(|v| v.parse::<u32>().ok()).filter(|v| (1..=31).contains(v)));
    let (month_value, day_value, mut precision) = match (month, day) {
        (Some(m), Some(dd)) => (m, dd, DatePrecision::Day),
        (Some(m), None) => (m, 1, DatePrecision::Month),
        (None, _) => (1, 1, DatePrecision::Year),
    };
    let mut seconds = 0;
    if precision == DatePrecision::Day
        && let Some(t) = time.and_then(|t| {
            let mut p = t.trim().split(':');
            let h: i64 = p.next()?.parse().ok()?;
            let m: i64 = p.next()?.parse().ok()?;
            let s: f64 = p.next().unwrap_or("0").parse().ok()?;
            ((0..24).contains(&h) && (0..60).contains(&m)).then(|| h * 3600 + m * 60 + s as i64)
        })
    {
        seconds = t;
        precision = DatePrecision::Time;
    }
    Some(((days_from_civil(year, month_value, day_value) * 86_400 + seconds) * 1000, precision))
}

/// Start of a game from its tags: `UTCDate`/`UTCTime` (platforms), else `Date` with
/// `StartTime` or `Time`.
pub fn start_of(date: impl Fn(&str) -> Option<String>) -> Option<(i64, DatePrecision)> {
    let utc = partial_date(date("UTCDate").as_deref(), date("UTCTime").as_deref());
    utc.or_else(|| partial_date(date("Date").as_deref(), date("StartTime").or_else(|| date("Time")).as_deref()))
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The side a name plays in a game, comparing case-insensitively.
pub fn side_of(game: &NewGame, names: &[String]) -> Option<Side> {
    let is = |player: &str| names.iter().any(|n| n.eq_ignore_ascii_case(player.trim()));
    match (is(&game.white.name), is(&game.black.name)) {
        (true, false) => Some(Side::White),
        (false, true) => Some(Side::Black),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHESSCOM: &str = r#"[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.10.31"]
[Round "-"]
[White "Alpha"]
[Black "Beta"]
[Result "1-0"]
[ECO "C50"]
[UTCDate "2026.10.31"]
[UTCTime "19:32:56"]
[WhiteElo "1500"]
[BlackElo "1490"]
[TimeControl "180+2"]
[Termination "Alpha won by checkmate"]
[EndDate "2026.10.31"]
[EndTime "19:39:20"]
[Link "https://www.chess.com/game/live/186299800014"]

1. e4 {[%clk 0:03:00]} 1... e5 {[%clk 0:02:59.3]} 2. Bc4 {[%clk 0:02:58]} 2... Nc6 {[%clk 0:02:57]} 3. Qh5 {[%clk 0:02:55]} 3... Nf6 {[%clk 0:02:50.5]} 4. Qxf7# {[%clk 0:02:54]} 1-0
"#;

    #[test]
    fn parses_moves_clocks_and_result() {
        let parsed = parse(CHESSCOM).unwrap();
        assert_eq!(parsed.variant, Variant::Standard);
        assert_eq!(parsed.initial_fen, None);
        assert_eq!(parsed.result, Some(GameResult::WhiteWins));
        assert!(parsed.ends_in_checkmate);
        let sans: Vec<&str> = parsed.moves.iter().map(|m| m.san.as_str()).collect();
        assert_eq!(sans, ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"]);
        assert_eq!(parsed.moves[0].uci, "e2e4");
        assert_eq!(parsed.moves[1].clock_ms, Some(179_300));
        assert_eq!(parsed.moves[5].clock_ms, Some(170_500));
        assert_eq!(parsed.tags.get("White"), Some("Alpha"));
        assert_eq!(parsed.tags.get("Round"), None, "'-' counts as missing");
    }

    #[test]
    fn file_game_links_to_chesscom() {
        let parsed = parse(CHESSCOM).unwrap();
        let game = game_from_file(CHESSCOM.to_owned(), &parsed).unwrap();
        assert_eq!(game.source, Source::Chesscom);
        assert_eq!(game.source_id, "live/186299800014");
        assert_eq!(game.url.as_deref(), Some("https://www.chess.com/game/live/186299800014"));
        assert_eq!(game.white.rating_after, Some(1500), "chess.com ratings are post-game");
        assert_eq!(game.white.rating_before, None);
        assert_eq!(game.termination, Termination::Checkmate);
        assert_eq!(game.time_class, Some(crate::game::TimeClass::Blitz));
        assert_eq!(game.started_at, Some(1_793_475_176_000));
        assert_eq!(game.ended_at, Some(1_793_475_560_000));
    }

    #[test]
    fn lichess_evals_and_ids() {
        let pgn = "[Event \"Rated blitz game\"]\n[Site \"https://lichess.org/L07dBpjM\"]\n[White \"A\"]\n[Black \"B\"]\n\
                   [Result \"0-1\"]\n[WhiteElo \"2300\"]\n[BlackElo \"3195\"]\n[WhiteRatingDiff \"-3\"]\n[BlackRatingDiff \"+1\"]\n\
                   [Termination \"Normal\"]\n\n1. b4 { [%eval -0.07] [%clk 0:03:00] } 1... g6 { [%eval #-3] [%clk 0:03:00] } 0-1\n";
        let parsed = parse(pgn).unwrap();
        assert_eq!(parsed.moves[0].eval_cp, Some(-7));
        assert_eq!(parsed.moves[1].eval_mate, Some(-3));
        assert_eq!(parsed.moves[1].clock_ms, Some(180_000));
        let game = game_from_file(pgn.to_owned(), &parsed).unwrap();
        assert_eq!((game.source, game.source_id.as_str()), (Source::Lichess, "L07dBpjM"));
        assert_eq!(game.rated, Some(true));
        assert_eq!(game.white.rating_before, Some(2300));
        assert_eq!(game.white.rating_after, Some(2297));
        assert_eq!(game.black.rating_after, Some(3196));
        assert_eq!(lichess_id("https://lichess.org/game/L07dBpjM"), Some("L07dBpjM".into()));
        assert_eq!(lichess_id("https://lichess.org/L07dBpjMabcd/black"), Some("L07dBpjM".into()));
        assert_eq!(lichess_id("https://lichess.org/@/someone"), None);
        assert_eq!(chesscom_id("https://www.chess.com/live/game/123"), Some("live/123".into()));
        assert_eq!(chesscom_id("https://www.chess.com/game/daily/9"), Some("daily/9".into()));
        assert_eq!(chesscom_id("https://www.chess.com/member/x"), None);
    }

    #[test]
    fn chess960_and_from_position() {
        // Start position 518 (the classical setup) written as a Chess960 game.
        let pgn = "[Variant \"Chess960\"]\n[SetUp \"1\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1\"]\n[Result \"*\"]\n\n\
                   1. Nf3 Nf6 2. g3 g6 3. Bg2 Bg7 4. O-O O-O *\n";
        let parsed = parse(pgn).unwrap();
        assert_eq!(parsed.variant, Variant::Chess960);
        assert!(parsed.initial_fen.is_some());
        assert_eq!(parsed.moves[6].san, "O-O");
        assert_eq!(parsed.moves[6].uci, "e1h1", "Chess960 castling is king-takes-rook");
        assert_eq!(parsed.result, None);
        assert_eq!(game_from_file(pgn.into(), &parsed).unwrap_err(), PgnError::Unfinished);

        let set_up = "[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n[Result \"1/2-1/2\"]\n\n1. e4 Kd7 1/2-1/2\n";
        let parsed = parse(set_up).unwrap();
        assert_eq!(parsed.variant, Variant::FromPosition);

        let standard_fen = "[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\"]\n\n1. e4 1-0\n";
        assert_eq!(parse(standard_fen).unwrap().variant, Variant::Standard);
    }

    #[test]
    fn rejects_bad_games() {
        assert_eq!(
            parse("[Result \"1-0\"]\n\n1. e4 e5 2. Ke3 1-0\n").unwrap_err(),
            PgnError::IllegalMove { ply: 3, san: "Ke3".into() }
        );
        assert!(matches!(
            parse("[Variant \"Crazyhouse\"]\n\n1. e4 *\n").unwrap_err(),
            PgnError::UnsupportedVariant(v) if v == "crazyhouse"
        ));
        assert!(matches!(parse("[FEN \"nonsense\"]\n\n1. e4 *\n").unwrap_err(), PgnError::InvalidFen(_)));
    }

    #[test]
    fn variations_and_other_comments_are_ignored() {
        let parsed = parse("1. e4 (1. d4 d5) e5 {a note [%cal Ge2e4]} 2. Nf3 $1 Nc6 1/2-1/2").unwrap();
        assert_eq!(parsed.moves.len(), 4);
        assert_eq!(parsed.moves[1].clock_ms, None);
    }

    #[test]
    fn splits_files() {
        let file = format!(
            "\u{feff}{CHESSCOM}\n[Event \"Second\"]\n[White \"C\"]\n\n1. d4 d5\n{{ [%clk 0:01:00]\n[%eval 0.3] }} 1/2-1/2\n\n\n1. e4 1-0\n"
        );
        let mut games = Vec::new();
        split_games(file.as_bytes(), |i, text| {
            games.push((i, text));
            ControlFlow::Continue(())
        })
        .unwrap();
        assert_eq!(games.len(), 2, "a comment line starting with [% is not a tag; a game without tags joins the previous");
        assert!(games[0].1.starts_with("[Event \"Live Chess\"]"));
        assert!(games[1].1.contains("[Event \"Second\"]"));
        assert_eq!(parse(&games[1].1).unwrap().moves[1].eval_cp, Some(30));

        let mut count = 0;
        split_games(file.as_bytes(), |_, _| {
            count += 1;
            ControlFlow::Break(())
        })
        .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn latin1_files_are_read() {
        let bytes = b"[White \"M\xfcller\"]\n[Result \"1-0\"]\n\n1. e4 1-0\n";
        let mut games = Vec::new();
        split_games(&bytes[..], |_, text| {
            games.push(text);
            ControlFlow::Continue(())
        })
        .unwrap();
        assert_eq!(parse(&games[0]).unwrap().tags.get("White"), Some("Müller"));
    }

    #[test]
    fn same_game_same_hash() {
        let pgn = "[White \"A\"]\n[Black \"B\"]\n[Date \"2020.01.01\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n";
        let a = game_from_file(pgn.into(), &parse(pgn).unwrap()).unwrap();
        let b = game_from_file(pgn.replace("\n\n", "\n\n\n"), &parse(pgn).unwrap()).unwrap();
        assert_eq!(a.source, Source::Pgn);
        assert_eq!(a.source_id, b.source_id);
        assert_eq!(a.source_id.len(), 32);
        let other = pgn.replace("e5", "c5");
        let c = game_from_file(other.clone(), &parse(&other).unwrap()).unwrap();
        assert_ne!(a.source_id, c.source_id);
    }

    #[test]
    fn fen_check() {
        assert!(is_valid_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"));
        assert!(is_valid_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1"));
        assert!(!is_valid_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 go infinite"));
        assert!(!is_valid_fen("8/8/8/8/8/8/8/8 w - - 0 1"), "no kings");
    }

    #[test]
    fn header_values() {
        assert_eq!(header(CHESSCOM, "UTCTime"), Some("19:32:56"));
        assert_eq!(header(CHESSCOM, "UTC"), None, "whole tag names only");
        assert_eq!(header(CHESSCOM, "Nope"), None);
    }

    #[test]
    fn terminations() {
        use GameResult::*;
        assert_eq!(termination_from_tag(Some("Hikaru won on time"), WhiteWins), Termination::Timeout);
        assert_eq!(termination_from_tag(Some("Time forfeit"), WhiteWins), Termination::Timeout);
        assert_eq!(termination_from_tag(Some("Game drawn by timeout vs insufficient material"), Draw), Termination::TimeoutVsInsufficient);
        assert_eq!(termination_from_tag(Some("Game drawn by 50-move rule"), Draw), Termination::FiftyMoves);
        assert_eq!(termination_from_tag(Some("X won - game abandoned"), BlackWins), Termination::Abandoned);
        assert_eq!(termination_from_tag(Some("Normal"), Draw), Termination::Draw);
        assert_eq!(termination_from_tag(None, WhiteWins), Termination::Other);
    }

    #[test]
    fn prepare_names_the_termination_from_the_board() {
        let mut game = NewGame::new(Source::Pgn, "x", "1. f3 e5 2. g4 Qh4# 0-1", GameResult::BlackWins);
        game.termination = Termination::Other;
        let prepared = prepare(game).unwrap();
        assert_eq!(prepared.game.termination, Termination::Checkmate);
        assert_eq!(prepared.moves.len(), 4);
    }

    #[test]
    fn timestamps() {
        assert_eq!(timestamp(Some("1970.01.01"), None), Some(0));
        assert_eq!(timestamp(Some("2026.12.01"), Some("00:00:01")), Some(1_796_083_201_000));
        assert_eq!(timestamp(Some("2026.??.??"), None), None, "complete dates only");
    }

    #[test]
    fn partial_dates() {
        use DatePrecision::*;
        let year_1858 = days_from_civil(1858, 1, 1) * 86_400_000;
        assert_eq!(partial_date(Some("1858.??.??"), None), Some((year_1858, Year)));
        assert_eq!(partial_date(Some("1858.??.??"), Some("12:00:00")), Some((year_1858, Year)), "no time without a day");
        assert_eq!(partial_date(Some("1924.03.??"), None), Some((days_from_civil(1924, 3, 1) * 86_400_000, Month)));
        assert_eq!(partial_date(Some("1924.03.15"), None).unwrap().1, Day);
        assert_eq!(partial_date(Some("1924.03.15"), Some("14:30:00")).unwrap().1, Time);
        assert_eq!(partial_date(Some("1924.03.15"), Some("??:??:??")).unwrap().1, Day);
        assert!(year_1858 < 0, "before 1970 is negative, and fine");
        for bad in ["????.??.??", "58.??.??", "", "abcd.01.01", "0999.01.01"] {
            assert_eq!(partial_date(Some(bad), None), None, "{bad}");
        }
    }

    #[test]
    fn file_games_keep_their_date() {
        let historic = "[Event \"Paris\"]\n[White \"Morphy\"]\n[Black \"Duke\"]\n[Date \"1858.??.??\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n";
        let game = game_from_file(historic.into(), &parse(historic).unwrap()).unwrap();
        assert_eq!(game.date_precision, DatePrecision::Year);
        assert_eq!(game.started_at, Some(days_from_civil(1858, 1, 1) * 86_400_000));
        let dated = "[Date \"2020.05.17\"]\n[Result \"1-0\"]\n\n1. e4 1-0\n";
        let game = game_from_file(dated.into(), &parse(dated).unwrap()).unwrap();
        assert_eq!(game.date_precision, DatePrecision::Day);
        let chesscom = game_from_file(CHESSCOM.into(), &parse(CHESSCOM).unwrap()).unwrap();
        assert_eq!(chesscom.date_precision, DatePrecision::Time, "UTCDate and UTCTime");
    }

    #[test]
    fn sides_by_name() {
        let mut game = NewGame::new(Source::Pgn, "x", "", GameResult::Draw);
        game.white.name = "Luftmensch".into();
        game.black.name = "Other".into();
        assert_eq!(side_of(&game, &["luftmensch".into()]), Some(Side::White));
        assert_eq!(side_of(&game, &["nobody".into()]), None);
    }
}
