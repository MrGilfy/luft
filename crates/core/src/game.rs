//! The internal game model. Every source (chess.com, Lichess, PGN file) is turned into a
//! [`NewGame`]; [`crate::pgn::prepare`] then checks its moves and turns it into a
//! [`PreparedGame`], which is what gets stored.

use serde::{Deserialize, Serialize};

/// Where a game comes from. Ratings of different sources are never compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Chesscom,
    Lichess,
    /// A PGN file without a link to a known platform.
    Pgn,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::Chesscom, Source::Lichess, Source::Pgn];

    pub fn id(self) -> &'static str {
        match self {
            Source::Chesscom => "chesscom",
            Source::Lichess => "lichess",
            Source::Pgn => "pgn",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

impl From<crate::Platform> for Source {
    fn from(platform: crate::Platform) -> Self {
        match platform {
            crate::Platform::Chesscom => Source::Chesscom,
            crate::Platform::Lichess => Source::Lichess,
        }
    }
}

/// The variants we import. Everything else (crazyhouse, bughouse, …) is skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Variant {
    Standard,
    /// Needs `UCI_Chess960` in the engine.
    Chess960,
    /// Standard rules from a set-up position.
    FromPosition,
}

impl Variant {
    pub fn id(self) -> &'static str {
        match self {
            Variant::Standard => "standard",
            Variant::Chess960 => "chess960",
            Variant::FromPosition => "from-position",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Variant::Standard, Variant::Chess960, Variant::FromPosition].into_iter().find(|v| v.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimeClass {
    Ultrabullet,
    Bullet,
    Blitz,
    Rapid,
    Classical,
    /// Correspondence: days per move.
    Daily,
}

impl TimeClass {
    pub const ALL: [TimeClass; 6] = [
        TimeClass::Ultrabullet,
        TimeClass::Bullet,
        TimeClass::Blitz,
        TimeClass::Rapid,
        TimeClass::Classical,
        TimeClass::Daily,
    ];

    pub fn id(self) -> &'static str {
        match self {
            TimeClass::Ultrabullet => "ultrabullet",
            TimeClass::Bullet => "bullet",
            TimeClass::Blitz => "blitz",
            TimeClass::Rapid => "rapid",
            TimeClass::Classical => "classical",
            TimeClass::Daily => "daily",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }
}

/// Clock settings of a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeControl {
    pub base_s: Option<u32>,
    pub increment_s: Option<u32>,
    pub days_per_turn: Option<u32>,
}

impl TimeControl {
    /// Parses the PGN `TimeControl` tag as both platforms write it: `"180"`, `"180+2"`,
    /// `"1/86400"` (chess.com daily: one move per 86400 s) or `"-"` (no clock).
    pub fn parse(tag: &str) -> Self {
        let tag = tag.trim();
        if let Some((moves, seconds)) = tag.split_once('/') {
            let days = seconds.parse::<u32>().ok().filter(|_| moves.trim() == "1").map(|s| (s / 86_400).max(1));
            return Self { days_per_turn: days, ..Self::default() };
        }
        let (base, inc) = tag.split_once('+').unwrap_or((tag, "0"));
        match (base.parse::<u32>(), inc.parse::<u32>()) {
            (Ok(base), Ok(inc)) => Self { base_s: Some(base), increment_s: Some(inc), days_per_turn: None },
            _ => Self::default(),
        }
    }

    /// Time class by Lichess's published rule: estimated duration = base + 40 × increment;
    /// below 30 s ultrabullet, 180 s bullet, 480 s blitz, 1500 s rapid, else classical.
    pub fn time_class(&self) -> Option<TimeClass> {
        if self.days_per_turn.is_some() {
            return Some(TimeClass::Daily);
        }
        let estimate = self.base_s? + 40 * self.increment_s.unwrap_or(0);
        Some(match estimate {
            0..30 => TimeClass::Ultrabullet,
            30..180 => TimeClass::Bullet,
            180..480 => TimeClass::Blitz,
            480..1500 => TimeClass::Rapid,
            _ => TimeClass::Classical,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub fn id(self) -> &'static str {
        match self {
            Side::White => "white",
            Side::Black => "black",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "white" => Some(Side::White),
            "black" => Some(Side::Black),
            _ => None,
        }
    }
}

/// How exact a game's start date is. PGN files often know only the day or the year
/// (`1858.??.??`); such dates are stored as the first moment of the period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatePrecision {
    /// Date and time of day (UTC).
    #[default]
    Time,
    /// Calendar day only.
    Day,
    Month,
    Year,
}

impl DatePrecision {
    pub fn id(self) -> &'static str {
        match self {
            DatePrecision::Time => "time",
            DatePrecision::Day => "day",
            DatePrecision::Month => "month",
            DatePrecision::Year => "year",
        }
    }
}

/// Result of a finished game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameResult {
    #[serde(rename = "1-0")]
    WhiteWins,
    #[serde(rename = "0-1")]
    BlackWins,
    #[serde(rename = "1/2-1/2")]
    Draw,
}

impl GameResult {
    pub fn pgn(self) -> &'static str {
        match self {
            GameResult::WhiteWins => "1-0",
            GameResult::BlackWins => "0-1",
            GameResult::Draw => "1/2-1/2",
        }
    }

    pub fn from_pgn(s: &str) -> Option<Self> {
        match s.trim() {
            "1-0" => Some(GameResult::WhiteWins),
            "0-1" => Some(GameResult::BlackWins),
            "1/2-1/2" => Some(GameResult::Draw),
            _ => None,
        }
    }

    pub fn outcome_for(self, side: Side) -> Outcome {
        match (self, side) {
            (GameResult::Draw, _) => Outcome::Draw,
            (GameResult::WhiteWins, Side::White) | (GameResult::BlackWins, Side::Black) => Outcome::Win,
            _ => Outcome::Loss,
        }
    }
}

/// The result from the user's point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

impl Outcome {
    pub fn id(self) -> &'static str {
        match self {
            Outcome::Win => "win",
            Outcome::Draw => "draw",
            Outcome::Loss => "loss",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Outcome::Win, Outcome::Draw, Outcome::Loss].into_iter().find(|o| o.id() == id)
    }
}

/// How a game ended, in one vocabulary for all sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Termination {
    Checkmate,
    Resignation,
    /// Lost on time.
    Timeout,
    /// Flag fell, but the opponent could not mate: draw.
    TimeoutVsInsufficient,
    /// The player left the game.
    Abandoned,
    Agreement,
    Repetition,
    Stalemate,
    InsufficientMaterial,
    FiftyMoves,
    /// A draw whose reason the source does not tell.
    Draw,
    Other,
}

impl Termination {
    pub fn id(self) -> &'static str {
        match self {
            Termination::Checkmate => "checkmate",
            Termination::Resignation => "resignation",
            Termination::Timeout => "timeout",
            Termination::TimeoutVsInsufficient => "timeout-vs-insufficient",
            Termination::Abandoned => "abandoned",
            Termination::Agreement => "agreement",
            Termination::Repetition => "repetition",
            Termination::Stalemate => "stalemate",
            Termination::InsufficientMaterial => "insufficient-material",
            Termination::FiftyMoves => "fifty-moves",
            Termination::Draw => "draw",
            Termination::Other => "other",
        }
    }

    pub fn from_id(id: &str) -> Self {
        [
            Termination::Checkmate,
            Termination::Resignation,
            Termination::Timeout,
            Termination::TimeoutVsInsufficient,
            Termination::Abandoned,
            Termination::Agreement,
            Termination::Repetition,
            Termination::Stalemate,
            Termination::InsufficientMaterial,
            Termination::FiftyMoves,
            Termination::Draw,
        ]
        .into_iter()
        .find(|t| t.id() == id)
        .unwrap_or(Termination::Other)
    }
}

/// One side of a game. Ratings are the ones of the game's own platform and pool.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    /// Rating when the game started (what the review's expected-points model uses).
    pub rating_before: Option<i32>,
    /// Rating after the game.
    pub rating_after: Option<i32>,
    /// `rating_before` was derived, not reported (chess.com only reports post-game ratings).
    pub rating_before_estimated: bool,
}

/// A finished game as a source delivers it, before its moves are checked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewGame {
    pub source: Source,
    /// Unique within the source: Lichess game ID, chess.com `live/<id>` or `daily/<id>`,
    /// for PGN files a hash of the game.
    pub source_id: String,
    /// The linked account the game was synced for; `None` for files.
    pub account: Option<String>,
    /// Page of the game on its platform.
    pub url: Option<String>,
    /// The PGN as delivered (with clock and evaluation comments).
    pub pgn: String,
    /// Set by `prepare` from the PGN; adapters may leave the default.
    pub variant: Variant,
    pub initial_fen: Option<String>,
    pub rated: Option<bool>,
    pub time_class: Option<TimeClass>,
    /// Raw time control as the source writes it; `"unlimited"` for games without a clock.
    pub time_control: Option<String>,
    pub clock: TimeControl,
    pub white: Player,
    pub black: Player,
    pub user_color: Option<Side>,
    pub result: GameResult,
    pub termination: Termination,
    /// Opening as the source names it (kept for reference; the list uses our own detection).
    pub source_eco: Option<String>,
    pub source_opening: Option<String>,
    /// UTC, milliseconds since the epoch.
    pub started_at: Option<i64>,
    /// How exact `started_at` is.
    pub date_precision: DatePrecision,
    pub ended_at: Option<i64>,
    /// The platform's own accuracy figures. Stored for comparisons, not shown.
    pub source_accuracy_white: Option<f64>,
    pub source_accuracy_black: Option<f64>,
    /// One side is a computer (e.g. Lichess "Stockfish level 3").
    pub vs_computer: bool,
}

impl NewGame {
    /// A game with only the required fields; the rest is filled in by the caller.
    pub fn new(source: Source, source_id: impl Into<String>, pgn: impl Into<String>, result: GameResult) -> Self {
        Self {
            source,
            source_id: source_id.into(),
            account: None,
            url: None,
            pgn: pgn.into(),
            variant: Variant::Standard,
            initial_fen: None,
            rated: None,
            time_class: None,
            time_control: None,
            clock: TimeControl::default(),
            white: Player::default(),
            black: Player::default(),
            user_color: None,
            result,
            termination: Termination::Other,
            source_eco: None,
            source_opening: None,
            started_at: None,
            date_precision: DatePrecision::Time,
            ended_at: None,
            source_accuracy_white: None,
            source_accuracy_black: None,
            vs_computer: false,
        }
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.user_color.map(|side| self.result.outcome_for(side))
    }

    pub fn player(&self, side: Side) -> &Player {
        match side {
            Side::White => &self.white,
            Side::Black => &self.black,
        }
    }
}

/// One half-move.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveRecord {
    pub san: String,
    /// In the game's castling notation (king-takes-rook for Chess960).
    pub uci: String,
    /// Zobrist hash of the position after the move (repetitions, opening lookup, the explorer under Openings).
    pub position_key: u64,
    /// Clock of the moving side after the move, from `[%clk]`.
    pub clock_ms: Option<u32>,
    /// The source's own evaluation after the move (`[%eval]`, Lichess), white's point of view.
    pub eval_cp: Option<i32>,
    pub eval_mate: Option<i32>,
}

/// A named opening from the bundled opening data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    pub eco: String,
    pub name: String,
    /// Half-moves into the game where the deepest named position was reached.
    pub ply: u32,
}

/// A game whose moves were checked, ready to be stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreparedGame {
    pub game: NewGame,
    pub moves: Vec<MoveRecord>,
    pub opening: Option<Opening>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_controls() {
        let blitz = TimeControl::parse("180+2");
        assert_eq!(blitz, TimeControl { base_s: Some(180), increment_s: Some(2), days_per_turn: None });
        assert_eq!(blitz.time_class(), Some(TimeClass::Blitz));
        assert_eq!(TimeControl::parse("180").time_class(), Some(TimeClass::Blitz));
        assert_eq!(TimeControl::parse("60").time_class(), Some(TimeClass::Bullet));
        assert_eq!(TimeControl::parse("15+0").time_class(), Some(TimeClass::Ultrabullet));
        assert_eq!(TimeControl::parse("600").time_class(), Some(TimeClass::Rapid));
        assert_eq!(TimeControl::parse("900+10").time_class(), Some(TimeClass::Rapid));
        assert_eq!(TimeControl::parse("1800").time_class(), Some(TimeClass::Classical));
        let daily = TimeControl::parse("1/259200");
        assert_eq!(daily.days_per_turn, Some(3));
        assert_eq!(daily.time_class(), Some(TimeClass::Daily));
        assert_eq!(TimeControl::parse("-"), TimeControl::default());
        assert_eq!(TimeControl::parse("-").time_class(), None);
    }

    #[test]
    fn outcomes() {
        assert_eq!(GameResult::WhiteWins.outcome_for(Side::White), Outcome::Win);
        assert_eq!(GameResult::WhiteWins.outcome_for(Side::Black), Outcome::Loss);
        assert_eq!(GameResult::Draw.outcome_for(Side::Black), Outcome::Draw);
        assert_eq!(GameResult::from_pgn("1/2-1/2"), Some(GameResult::Draw));
        assert_eq!(GameResult::from_pgn("*"), None);
    }

    #[test]
    fn ids_round_trip() {
        for s in Source::ALL {
            assert_eq!(Source::from_id(s.id()), Some(s));
        }
        for c in TimeClass::ALL {
            assert_eq!(TimeClass::from_id(c.id()), Some(c));
        }
        assert_eq!(Termination::from_id("fifty-moves"), Termination::FiftyMoves);
        assert_eq!(Termination::from_id("whatever"), Termination::Other);
        assert_eq!(Variant::from_id("from-position"), Some(Variant::FromPosition));
    }
}
