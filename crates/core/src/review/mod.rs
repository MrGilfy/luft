//! The Game Review: from the engine lines of every position of a game to expected points,
//! move classes, accuracy, phases and key moments. Pure logic, no engine and no database: the
//! analysis runner feeds it the searched lines.
//!
//! The rules follow chess.com's public description (expected points lost against the best
//! move; Brilliant, Great, Miss in words), with our own model and our own limits
//! (`docs/review.md`). Accuracy follows the method Lichess
//! documents (`accuracy.rs`), phases its divider (`phases.rs`).

pub mod accuracy;
pub mod ep_model;
pub mod phases;

use serde::{Deserialize, Serialize};
use shakmaty::{CastlingMode, Chess, Color, Move, Position, Role, Square, fen::Fen, uci::UciMove};

pub use ep_model::{ExpectedPoints, FittedModel, LichessCurve};

use crate::{
    game::Side,
    opening,
    uci::Score,
};

/// One engine line of a position: score from the side to move's point of view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub score: Score,
    /// UCI moves, in the castling notation the engine was given (king-takes-rook in Chess960).
    pub pv: Vec<String>,
    pub depth: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MoveClass {
    Brilliant,
    Great,
    Best,
    Excellent,
    Good,
    Book,
    Forced,
    Inaccuracy,
    Mistake,
    Miss,
    Blunder,
}

impl MoveClass {
    pub const ALL: [MoveClass; 11] = [
        MoveClass::Brilliant,
        MoveClass::Great,
        MoveClass::Best,
        MoveClass::Excellent,
        MoveClass::Good,
        MoveClass::Book,
        MoveClass::Forced,
        MoveClass::Inaccuracy,
        MoveClass::Mistake,
        MoveClass::Miss,
        MoveClass::Blunder,
    ];

    pub fn id(self) -> &'static str {
        match self {
            MoveClass::Brilliant => "brilliant",
            MoveClass::Great => "great",
            MoveClass::Best => "best",
            MoveClass::Excellent => "excellent",
            MoveClass::Good => "good",
            MoveClass::Book => "book",
            MoveClass::Forced => "forced",
            MoveClass::Inaccuracy => "inaccuracy",
            MoveClass::Mistake => "mistake",
            MoveClass::Miss => "miss",
            MoveClass::Blunder => "blunder",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Classes that point at a problem.
    pub fn is_problem(self) -> bool {
        matches!(self, MoveClass::Inaccuracy | MoveClass::Mistake | MoveClass::Miss | MoveClass::Blunder)
    }
}

/// Limits of the base classes in expected points lost (adjustable in the settings).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thresholds {
    pub excellent: f64,
    pub good: f64,
    pub inaccuracy: f64,
    pub mistake: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self { excellent: 0.02, good: 0.05, inaccuracy: 0.10, mistake: 0.20 }
    }
}

impl Thresholds {
    /// Identifies the thresholds in stored analyses (`analyses.thresholds_hash`).
    pub fn key(&self) -> String {
        format!("t1:{}/{}/{}/{}", self.excellent, self.good, self.inaccuracy, self.mistake)
    }
}

/// The limits of the special classes. "Generosity" makes
/// the conditions easier for lower ratings: g = (1500 − rating) / 1000, clamped to −0.6..0.9.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Special {
    /// Great: the second-best line must lose at least this many expected points more.
    pub only_move_gap: f64,
    /// Great: no Great when the position is hopeless anyway.
    pub great_min_ep: f64,
    /// Great: a recapture (on the square where the opponent just captured) can be Great.
    pub great_recaptures: bool,
    /// Great: … unless more than one piece can recapture (choosing the right one can be Great).
    pub great_choice_recaptures: bool,
    /// Brilliant: the opponent can win a piece (no pawn) by a capture worth at least this much
    /// more than the move itself took (pawn units).
    pub brilliant_offer: i32,
    /// Brilliant: the move loses at most this many expected points.
    pub brilliant_max_loss: f64,
    /// Brilliant: the mover stands at least this well after the move (pawns).
    pub brilliant_min_after: f64,
    /// Brilliant: not when the best other move already stands this well (pawns, or a mate).
    pub brilliant_max_alternative: f64,
    /// Miss: the opponent's previous move lost at least …
    pub miss_opponent_loss: f64,
    /// Miss: … and this move gives back at least this share of it …
    pub miss_share: f64,
    /// Miss: … and leaves expected points below this (no winning position left).
    pub miss_max_after: f64,
    /// Miss: how far back (in half-moves) the opponent's mistake may lie: 1 = the move just
    /// before, 3 = also the opponent's move before that.
    pub miss_window: u32,
    /// Miss: the mover must stand at least this well before the move (an advantage to keep).
    pub miss_min_before: f64,
    /// How much generosity moves a threshold (expected points per unit of g).
    pub generosity: f64,
    /// Decided positions: when one side stands at least this well (pawns, or a mate) before and
    /// after a move, the move gets no problem class; its class comes from the rating-independent
    /// curve, at most Good. At low ratings even +9 is far from a sure win on the fitted curve,
    /// so allowing a mate there would otherwise read as a Mistake.
    pub decided_pawns: f64,
    /// … except for a forced mate in at most this many moves: the losing side newly allowing one
    /// makes a Mistake, the winning side letting its own go (no mate left after the move) a Miss.
    pub decided_short_mate: i32,
    /// Two searches disagree about a move (its own line before it, and the position after it) when
    /// their expected points differ by more than this. The one after the move is believed then: it
    /// looks further along the move that was played.
    pub contradiction: f64,
}

impl Default for Special {
    fn default() -> Self {
        Self {
            only_move_gap: 0.15,
            great_min_ep: 0.30,
            great_recaptures: false,
            great_choice_recaptures: true,
            brilliant_offer: 1,
            brilliant_max_loss: 0.02,
            brilliant_min_after: -0.5,
            brilliant_max_alternative: 12.0,
            miss_opponent_loss: 0.10,
            miss_share: 0.3,
            miss_max_after: 0.90,
            miss_window: 5,
            miss_min_before: 0.60,
            generosity: 0.05,
            decided_pawns: 7.0,
            decided_short_mate: 3,
            contradiction: 0.05,
        }
    }
}

/// Plays `moves` from the start position; `None` if a move is illegal. Returns the final
/// position and whether it has no legal moves (mate or stalemate).
pub fn play_line(initial_fen: Option<&str>, chess960: bool, moves: &[String]) -> Option<(Chess, bool)> {
    let pos = play_through(initial_fen, chess960, moves, |_| {})?;
    let over = pos.legal_moves().is_empty();
    Some((pos, over))
}

/// The position after `moves`; `seen` gets every position on the way, the first and the last too.
pub(crate) fn play_through(initial_fen: Option<&str>, chess960: bool, moves: &[String], mut seen: impl FnMut(&Chess)) -> Option<Chess> {
    let mode = if chess960 { CastlingMode::Chess960 } else { CastlingMode::Standard };
    let mut pos: Chess = match initial_fen {
        None => Chess::default(),
        Some(fen) => {
            let fen: Fen = fen.parse().ok()?;
            match fen.clone().into_position(mode) {
                Ok(p) => p,
                Err(_) => fen.into_position(CastlingMode::Chess960).ok()?,
            }
        }
    };
    seen(&pos);
    for uci in moves {
        let m = parse_move(&pos, uci, mode)?;
        pos.play_unchecked(m);
        seen(&pos);
    }
    Some(pos)
}

/// The class of a move: Best only for the engine's move or a move evaluated at least as well
/// (the same evaluation, or a better one where the searches differ), otherwise the class of its
/// loss in expected points (no special classes). `best` and `after` are the mover's view.
pub fn move_class(is_best: bool, best: Score, after: Score, loss: f64, thresholds: &Thresholds) -> MoveClass {
    if is_best || rank(after) >= rank(best) { MoveClass::Best } else { class_for_loss(loss, thresholds) }
}

/// Orders scores from the mover's view: a faster mate is better, a later mate against is better.
fn rank(score: Score) -> i32 {
    match score {
        Score::Cp(cp) => cp.clamp(-9_000, 9_000),
        Score::Mate(n) if n > 0 => 10_000 - n,
        Score::Mate(n) => -10_000 - n,
    }
}

/// The class for a loss in expected points, for a move that is not Best (see `move_class`):
/// even a loss of almost nothing is at most Excellent. In a decided position nearly every move
/// loses less than a thousandth of an expected point, so a loss threshold made many of them Best.
pub fn class_for_loss(loss: f64, thresholds: &Thresholds) -> MoveClass {
    if loss <= thresholds.excellent {
        MoveClass::Excellent
    } else if loss <= thresholds.good {
        MoveClass::Good
    } else if loss <= thresholds.inaccuracy {
        MoveClass::Inaccuracy
    } else if loss <= thresholds.mistake {
        MoveClass::Mistake
    } else {
        MoveClass::Blunder
    }
}

fn generosity(rating: Option<i32>) -> f64 {
    (((1500 - rating.unwrap_or(1500)) as f64) / 1000.0).clamp(-0.6, 0.9)
}

/// Everything the review needs about a game.
pub struct GameInput<'a> {
    /// `None`: standard start position.
    pub initial_fen: Option<&'a str>,
    pub chess960: bool,
    /// Moves in UCI (king-takes-rook castling for Chess960).
    pub moves: &'a [String],
    /// Engine lines for every position, start included (`moves.len() + 1` entries), best first.
    /// Terminal positions (mate, stalemate) may have none.
    pub lines: &'a [Vec<Line>],
    /// Pre-game ratings of White and Black (game's own platform).
    pub ratings: [Option<i32>; 2],
    /// The user's side, if known.
    pub user: Option<Side>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Opening,
    Middlegame,
    Endgame,
}

impl Phase {
    pub fn from_id(id: &str) -> Option<Self> {
        [Phase::Opening, Phase::Middlegame, Phase::Endgame].into_iter().find(|p| p.id() == id)
    }

    pub fn id(self) -> &'static str {
        match self {
            Phase::Opening => "opening",
            Phase::Middlegame => "middlegame",
            Phase::Endgame => "endgame",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoveReview {
    /// 1 = first half-move.
    pub ply: u32,
    pub color: Side,
    pub best_uci: Option<String>,
    /// Expected points of the mover before (best play) and after the move.
    pub ep_before: f64,
    pub ep_after: f64,
    pub ep_loss: f64,
    pub class: MoveClass,
    pub is_only_move: bool,
    pub is_key_moment: bool,
    pub accuracy: f64,
    pub phase: Phase,
    /// The searches before and after the move contradict each other (`Special::contradiction`);
    /// the analysis then searches the position after it again, deeper. Not stored.
    #[serde(default, skip_serializing)]
    pub contradicted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerReview {
    pub color: Side,
    pub accuracy: Option<f64>,
    pub accuracy_opening: Option<f64>,
    pub accuracy_middlegame: Option<f64>,
    pub accuracy_endgame: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Review {
    pub moves: Vec<MoveReview>,
    pub players: Vec<PlayerReview>,
    /// Position index (0 = start) where middlegame and endgame begin.
    pub middlegame_ply: Option<u32>,
    pub endgame_ply: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReviewError {
    #[error("invalid start position")]
    InvalidFen,
    #[error("illegal move {0} at half-move {1}")]
    IllegalMove(String, usize),
    #[error("engine lines missing for position {0}")]
    MissingLines(usize),
}

/// What a position is worth, for the side to move.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Score(Score),
    /// The side to move is checkmated.
    Mated,
    /// Stalemate or insufficient material.
    Draw,
}

impl Value {
    /// White's win% for accuracy.
    fn white_win(self, white_to_move: bool) -> f64 {
        match self {
            Value::Score(s) => accuracy::win_percent(if white_to_move { s } else { s.flip() }),
            Value::Mated => {
                if white_to_move {
                    0.0
                } else {
                    100.0
                }
            }
            Value::Draw => 50.0,
        }
    }
}

fn material(pos: &Chess, color: Color) -> i32 {
    let b = pos.board();
    let side = b.by_color(color);
    [(Role::Pawn, 1), (Role::Knight, 3), (Role::Bishop, 3), (Role::Rook, 5), (Role::Queen, 9)]
        .iter()
        .map(|(role, value)| (b.by_role(*role) & side).count() as i32 * value)
        .sum()
}

/// A UCI move in `pos`; shakmaty accepts both castling notations (e1g1 and e1h1).
fn parse_move(pos: &Chess, uci: &str, _mode: CastlingMode) -> Option<Move> {
    uci.parse::<UciMove>().ok()?.to_move(pos).ok()
}

/// Same move in either castling notation (e1g1 / e1h1).
fn same_move(pos: &Chess, a: &str, b: &str, mode: CastlingMode) -> bool {
    if a == b {
        return true;
    }
    match (parse_move(pos, a, mode), parse_move(pos, b, mode)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// A score in pawns from the side to move; mate as ±100.
fn pawns(score: Score) -> f64 {
    match score {
        Score::Cp(cp) => f64::from(cp) / 100.0,
        Score::Mate(n) => if n > 0 { 100.0 } else { -100.0 },
    }
}

/// Is the move at index `i` of `moves` a recapture: a capture on the square where the
/// opponent's move just before captured?
pub fn is_recapture(initial_fen: Option<&str>, chess960: bool, moves: &[String], i: usize) -> bool {
    if i == 0 || i >= moves.len() {
        return false;
    }
    let mode = if chess960 { CastlingMode::Chess960 } else { CastlingMode::Standard };
    let Some((before, _)) = play_line(initial_fen, chess960, &moves[..i - 1]) else { return false };
    let Some(previous) = parse_move(&before, &moves[i - 1], mode) else { return false };
    let mut pos = before;
    pos.play_unchecked(previous);
    let Some(played) = parse_move(&pos, &moves[i], mode) else { return false };
    recaptures(&previous, &played)
}

/// No other legal move captures on the square `played` captures on.
fn only_recapture(pos: &Chess, played: &Move) -> bool {
    pos.legal_moves().iter().filter(|m| m.is_capture() && m.to() == played.to()).count() <= 1
}

/// `played` captures on the square where `previous` (the opponent's move) captured.
fn recaptures(previous: &Move, played: &Move) -> bool {
    previous.is_capture() && played.is_capture() && previous.to() == played.to()
}

fn piece_value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 100,
    }
}

/// What the side to move wins on `square` when both sides keep taking there with the cheapest
/// piece, as long as it pays. Legal moves only, so a pinned piece does not take.
fn exchange(pos: &Chess, square: Square) -> i32 {
    let moves = pos.legal_moves();
    let Some(m) = moves.iter().filter(|m| m.is_capture() && m.to() == square).min_by_key(|m| piece_value(m.role())) else {
        return 0;
    };
    let taken = m.capture().map_or(0, piece_value);
    let mut next = pos.clone();
    next.play_unchecked(*m);
    (taken - exchange(&next, square)).max(0)
}

/// The pieces (no pawns) the side to move can win by a capture, with what each brings after
/// the exchange on its square.
fn winnable_pieces(pos: &Chess) -> Vec<(Square, i32)> {
    let mut out: Vec<(Square, i32)> = Vec::new();
    for m in pos.legal_moves().iter().filter(|m| m.capture().is_some_and(|role| role != Role::Pawn)) {
        let mut next = pos.clone();
        next.play_unchecked(*m);
        let gain = m.capture().map_or(0, piece_value) - exchange(&next, m.to());
        match out.iter_mut().find(|(square, _)| *square == m.to()) {
            Some(entry) => entry.1 = entry.1.max(gain),
            None => out.push((m.to(), gain)),
        }
    }
    out.retain(|(_, gain)| *gain > 0);
    out
}

/// Does `played` offer a piece: can the opponent win one that is worth at least `least` more
/// than the move took? Whether it is wise to take it does not matter. A piece that stood there to
/// be won just the same after the mover's previous move (`earlier`: the position then) is
/// only left hanging, not offered.
fn offers_a_piece(pos: &Chess, played: &Move, after: &Chess, earlier: Option<&Chess>, least: i32) -> bool {
    let me = pos.turn();
    let balance = |p: &Chess| material(p, me) - material(p, !me);
    let took = balance(after) - balance(pos);
    let offered: Vec<_> = winnable_pieces(after).into_iter().filter(|(_, gain)| gain - took >= least).collect();
    if offered.is_empty() {
        return false;
    }
    let before = earlier.map(winnable_pieces).unwrap_or_default();
    offered.iter().any(|(square, gain)| *square == played.to() || !before.iter().any(|(s, g)| s == square && g >= gain))
}

/// Each position's value: mate or draw on the board, else the engine's best line.
fn position_values(positions: &[Chess], lines: &[Vec<Line>]) -> Result<Vec<Value>, ReviewError> {
    positions
        .iter()
        .enumerate()
        .map(|(i, pos)| {
            if pos.is_checkmate() {
                Ok(Value::Mated)
            } else if pos.is_stalemate() || pos.is_insufficient_material() {
                Ok(Value::Draw)
            } else {
                lines.get(i).and_then(|l| l.first()).map(|l| Value::Score(l.score)).ok_or(ReviewError::MissingLines(i))
            }
        })
        .collect()
}

/// One side's accuracy in the opening, middlegame and endgame as [`review`] computes it (on
/// each phase's slice of positions, with its weights), over the moves `keep` accepts (by ply).
/// `None` when the moves or lines do not fit the game.
pub fn phase_accuracy(
    initial_fen: Option<&str>,
    chess960: bool,
    moves: &[String],
    lines: &[Vec<Line>],
    review: &Review,
    side: Side,
    keep: impl Fn(u32) -> bool,
) -> Option<[Option<f64>; 3]> {
    let mode = if chess960 { CastlingMode::Chess960 } else { CastlingMode::Standard };
    let (start, _) = play_line(initial_fen, chess960, &[])?;
    let mut positions = vec![start];
    for uci in moves {
        let mut next = positions.last()?.clone();
        next.play_unchecked(parse_move(&next, uci, mode)?);
        positions.push(next);
    }
    let values = position_values(&positions, lines).ok()?;
    let win: Vec<f64> = values.iter().zip(&positions).map(|(v, p)| v.white_win(p.turn() == Color::White)).collect();
    let white_first = positions[0].turn() == Color::White;
    let last = win.len() - 1;
    let of = |from: usize, to: usize| -> Option<f64> {
        if to <= from {
            return None;
        }
        let white_starts = from.is_multiple_of(2) == white_first;
        let (w, b) = accuracy::game_accuracy_of(&win[from..=to], white_starts, |i| keep((from + i + 1) as u32));
        if side == Side::White { w } else { b }
    };
    let (middle, end) = (review.middlegame_ply.map(|v| v as usize), review.endgame_ply.map(|v| v as usize));
    let m = middle.unwrap_or(last).min(last);
    let e = end.unwrap_or(last).min(last);
    Some([of(0, m), middle.and_then(|_| of(m, e)), end.and_then(|_| of(e, last))])
}

/// Reviews a game.
pub fn review(
    input: &GameInput<'_>,
    model: &dyn ExpectedPoints,
    thresholds: &Thresholds,
    special: &Special,
) -> Result<Review, ReviewError> {
    let mode = if input.chess960 { CastlingMode::Chess960 } else { CastlingMode::Standard };
    let start: Chess = match input.initial_fen {
        None => Chess::default(),
        Some(fen) => {
            let fen: Fen = fen.parse().map_err(|_| ReviewError::InvalidFen)?;
            match fen.clone().into_position(mode) {
                Ok(pos) => pos,
                Err(_) => fen.into_position(CastlingMode::Chess960).map_err(|_| ReviewError::InvalidFen)?,
            }
        }
    };

    // Replay: positions, legal move counts, book status, values.
    let mut positions = vec![start];
    let mut played_moves = Vec::with_capacity(input.moves.len());
    for (i, uci) in input.moves.iter().enumerate() {
        let pos = positions.last().expect("start position").clone();
        let m = parse_move(&pos, uci, mode).ok_or_else(|| ReviewError::IllegalMove(uci.clone(), i + 1))?;
        let mut next = pos;
        next.play_unchecked(m);
        played_moves.push(m);
        positions.push(next);
    }
    let values = position_values(&positions, input.lines)?;

    let side_of = |pos: &Chess| if pos.turn() == Color::White { Side::White } else { Side::Black };
    let rating_of = |side: Side| input.ratings[usize::from(side == Side::Black)];
    let ep_value = |value: Value, rating: Option<i32>| match value {
        Value::Score(s) => model.ep(s, rating),
        Value::Mated => 0.0,
        Value::Draw => 0.5,
    };

    let boards: Vec<_> = positions.iter().map(|p| p.board().clone()).collect();
    let (middle, end) = phases::divide(&boards);
    let phase_of = |index: usize| match (middle, end) {
        (_, Some(e)) if index >= e => Phase::Endgame,
        (Some(m), _) if index >= m => Phase::Middlegame,
        _ => Phase::Opening,
    };

    let mut in_book = input.initial_fen.is_none() && !input.chess960;
    let mut moves: Vec<MoveReview> = Vec::with_capacity(input.moves.len());
    for (i, played) in played_moves.iter().enumerate() {
        let pos = &positions[i];
        let after = &positions[i + 1];
        let color = side_of(pos);
        let rating = rating_of(color);
        let g = generosity(rating) * special.generosity;
        let lines = input.lines.get(i).ok_or(ReviewError::MissingLines(i))?;
        let best = lines.first().ok_or(ReviewError::MissingLines(i))?;
        let best_uci = best.pv.first().cloned();
        let ep_before = ep_value(Value::Score(best.score), rating);
        let played_uci = &input.moves[i];
        let is_best = best_uci.as_deref().is_some_and(|b| same_move(pos, b, played_uci, mode));
        // Prefer the played move's own line of this search (same depth as the best line), unless
        // the search of the position after it says something clearly different (a mate that is not
        // there, for example). The engine's first choice keeps its line: the two scores of a
        // comparison then still come from one search.
        let score_after_move = match values[i + 1] {
            Value::Score(s) => s.flip(),
            Value::Mated => Score::Mate(1),
            Value::Draw => Score::Cp(0),
        };
        let searched = lines.iter().find(|l| l.pv.first().is_some_and(|m| same_move(pos, m, played_uci, mode)));
        let contradicted = !is_best
            && searched.is_some_and(|l| (model.ep(l.score, rating) - model.ep(score_after_move, rating)).abs() > special.contradiction);
        let own_line = searched.filter(|_| !contradicted);
        let score_after = own_line.map_or(score_after_move, |l| l.score);
        let ep_after = model.ep(score_after, rating);
        let ep_loss = if is_best { 0.0 } else { (ep_before - ep_after).max(0.0) };

        let legal = pos.legal_moves().len();
        let mut class = move_class(is_best, best.score, score_after, ep_loss, thresholds);

        // Decided: the same side stands clearly better before and after the move.
        let (before_pawns, after_pawns) = (pawns(best.score), pawns(score_after));
        let decided = (before_pawns >= special.decided_pawns && after_pawns >= special.decided_pawns)
            || (before_pawns <= -special.decided_pawns && after_pawns <= -special.decided_pawns);
        if decided && class != MoveClass::Best {
            let loss = (LichessCurve.ep(best.score, None) - LichessCurve.ep(score_after, None)).max(0.0);
            class = class_for_loss(loss, thresholds);
            if class.is_problem() {
                class = MoveClass::Good;
            }
            // Lost, but no mate was forced yet, and now a short one is.
            let mated_soon = matches!(score_after, Score::Mate(n) if (-special.decided_short_mate..0).contains(&n));
            if mated_soon && !matches!(best.score, Score::Mate(_)) {
                class = MoveClass::Mistake;
            }
            // Won, with a short mate on the board, and after the move there is no forced mate left.
            let mate_on_board = matches!(best.score, Score::Mate(n) if (1..=special.decided_short_mate).contains(&n));
            if mate_on_board && !matches!(score_after, Score::Mate(_)) {
                class = MoveClass::Miss;
            }
        }

        // Book: as long as every move so far was theory, unless the move loses like a Mistake.
        let key = after.zobrist_hash::<shakmaty::zobrist::Zobrist64>(shakmaty::EnPassantMode::Legal).0;
        in_book = in_book && opening::contains(key);
        if in_book && ep_loss < thresholds.inaccuracy {
            class = MoveClass::Book;
        }

        // Only good move.
        let second = lines.get(1).map(|l| ep_value(Value::Score(l.score), rating));
        let is_only_move = legal > 1 && is_best && second.is_some_and(|s| ep_before - s >= special.only_move_gap - g);

        if legal == 1 {
            class = MoveClass::Forced;
        } else if class != MoveClass::Book {
            // Miss: the opponent's recent mistake is not punished (part of the advantage it gave
            // is handed back).
            if class.is_problem() {
                let window = special.miss_window.max(1) as usize;
                let opponent_loss = moves
                    .iter()
                    .rev()
                    .take(window)
                    .filter(|m| m.color != color)
                    .map(|m| m.ep_loss)
                    .fold(0.0, f64::max);
                let given_back = ep_loss >= opponent_loss * special.miss_share;
                if opponent_loss >= special.miss_opponent_loss
                    && given_back
                    && ep_before >= special.miss_min_before
                    && ep_after < special.miss_max_after + g
                {
                    class = MoveClass::Miss;
                }
            }
            let recapture = i > 0 && recaptures(&played_moves[i - 1], played) && (!special.great_choice_recaptures || only_recapture(pos, played));
            if is_only_move && ep_before >= special.great_min_ep - g && (special.great_recaptures || !recapture) {
                class = MoveClass::Great;
            }
            // Brilliant: a piece is offered, taken or not, and the move is still (nearly) the
            // best one. It need not be the only good move, nor come before the game is won; only
            // where another move wins outright anyway it is none. Not out of check.
            let alternative = lines
                .iter()
                .find(|l| !l.pv.first().is_some_and(|m| same_move(pos, m, played_uci, mode)))
                .map(|l| pawns(l.score));
            if ep_loss <= special.brilliant_max_loss
                && after_pawns >= special.brilliant_min_after
                && alternative.is_none_or(|a| a < special.brilliant_max_alternative)
                && !pos.is_check()
                && offers_a_piece(pos, played, after, i.checked_sub(1).map(|j| &positions[j]), special.brilliant_offer)
            {
                class = MoveClass::Brilliant;
            }
        }

        let white_to_move = pos.turn() == Color::White;
        let win_before = values[i].white_win(white_to_move);
        let win_after = values[i + 1].white_win(!white_to_move);
        let (mover_before, mover_after) =
            if white_to_move { (win_before, win_after) } else { (100.0 - win_before, 100.0 - win_after) };

        moves.push(MoveReview {
            ply: i as u32 + 1,
            color,
            best_uci,
            ep_before,
            ep_after,
            ep_loss,
            class,
            is_only_move,
            is_key_moment: false,
            accuracy: accuracy::move_accuracy(mover_before, mover_after),
            phase: phase_of(i),
            contradicted,
        });
    }

    mark_key_moments(&mut moves);

    // Accuracy per player, overall and per phase (on the slices of positions of each phase).
    let win: Vec<f64> = values
        .iter()
        .zip(&positions)
        .map(|(v, p)| v.white_win(p.turn() == Color::White))
        .collect();
    let white_first = positions[0].turn() == Color::White;
    let accuracy_of = |from: usize, to: usize| -> (Option<f64>, Option<f64>) {
        if to <= from {
            return (None, None);
        }
        let white_starts = from.is_multiple_of(2) == white_first;
        accuracy::game_accuracy(&win[from..=to], white_starts)
    };
    let last = win.len() - 1;
    let m = middle.unwrap_or(last).min(last);
    let e = end.unwrap_or(last).min(last);
    let overall = accuracy_of(0, last);
    let opening_acc = accuracy_of(0, m);
    let middle_acc = if middle.is_some() { accuracy_of(m, e) } else { (None, None) };
    let end_acc = if end.is_some() { accuracy_of(e, last) } else { (None, None) };
    let players = [Side::White, Side::Black]
        .into_iter()
        .map(|color| {
            let pick = |pair: (Option<f64>, Option<f64>)| if color == Side::White { pair.0 } else { pair.1 };
            PlayerReview {
                color,
                accuracy: pick(overall),
                accuracy_opening: pick(opening_acc),
                accuracy_middlegame: pick(middle_acc),
                accuracy_endgame: pick(end_acc),
            }
        })
        .collect();

    Ok(Review { moves, players, middlegame_ply: middle.map(|v| v as u32), endgame_ply: end.map(|v| v as u32) })
}

/// Key moments: every Mistake, Miss and Blunder of both players, plus Brilliant and Great moves,
/// so the list matches the class counts of the summary. In game order (the move list's order).
fn mark_key_moments(moves: &mut [MoveReview]) {
    for m in moves.iter_mut() {
        m.is_key_moment = matches!(
            m.class,
            MoveClass::Mistake | MoveClass::Miss | MoveClass::Blunder | MoveClass::Brilliant | MoveClass::Great
        );
    }
}

#[cfg(test)]
mod tests;
