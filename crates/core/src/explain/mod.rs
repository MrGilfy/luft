//! Rule-based move explanations: facts about a move that the engine's lines and the board
//! prove. No guessing: a motif is reported only when it shows up along the engine's line (the
//! opponent's best reply line after the move played, or the best line instead of it), the same
//! way puzzle taggers check motifs along a known solution. Sentences are built from these facts
//! by the UI, with templates in the string catalog.
//!
//! Facts are computed on demand from stored analysis data; nothing is stored, so improved rules
//! apply to every analyzed game at once.

mod good;
pub mod idea;
pub(crate) mod motifs;
mod position;
mod see;
#[cfg(test)]
mod tests;

use serde::Serialize;
use shakmaty::{Bitboard, Chess, Color, Move, Position, Rank, Role, Square, attacks, san::SanPlus, uci::UciMove};

use crate::{
    review::{Line, MoveClass, Review},
    uci::Score,
};
pub use motifs::Motif;
pub use position::Hint;
pub use see::see;

/// Half-moves of an engine line that are read. Longer lines drift into moves nobody would
/// call a consequence of the move in question.
pub const LOOKAHEAD: usize = 10;

/// Smallest drop of the evaluation (centipawns) that a material fact explains.
pub const MATERIAL_DROP: i32 = 50;

/// Material value in pawns (king: 0, it is never traded).
pub fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 0,
    }
}

/// A piece on a square, as facts name it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PieceAt {
    /// `pawn`, `knight`, `bishop`, `rook`, `queen`, `king`.
    pub piece: &'static str,
    /// `e5`.
    pub square: String,
    pub color: &'static str,
}

impl PieceAt {
    pub fn new(role: Role, color: Color, square: Square) -> Self {
        let piece = match role {
            Role::Pawn => "pawn",
            Role::Knight => "knight",
            Role::Bishop => "bishop",
            Role::Rook => "rook",
            Role::Queen => "queen",
            Role::King => "king",
        };
        Self { piece, square: square.to_string(), color: if color == Color::White { "white" } else { "black" } }
    }

    fn of(pos: &Chess, square: Square) -> Option<Self> {
        pos.board().piece_at(square).map(|p| Self::new(p.role, p.color, square))
    }
}

/// What one side wins along a line, piece by piece: the pieces it takes (`won`, where they are
/// taken) and the pieces it gives for them (`gave`), after equal trades cancel out (a queen for
/// a queen); the pending capture at the end of the line included. Adds up to the amount.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Trade {
    pub won: Vec<PieceAt>,
    pub gave: Vec<PieceAt>,
}

/// A line of moves in SAN, as the UI shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LineRef {
    /// Half-move number of the first move (1 = White's first move of the game).
    pub from_ply: u32,
    pub san: Vec<String>,
    /// The same moves in UCI, as the engine gave them.
    pub uci: Vec<String>,
    /// Index of the move the fact is about: the capture that wins the material, the
    /// promotion or the mate.
    pub key: usize,
    /// Index of the move that sets up the motif (the fork, the skewer, the uncovering move),
    /// when it is not the key move.
    pub motif: Option<usize>,
}

/// One proven fact about a move. The first fact of [`explain`]'s result is the main one; a
/// second one is a different, directly relevant point (at most two).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fact {
    /// After the move played the opponent mates by force. Always the only fact. Mate facts
    /// carry their line only for a short mate the line plays out (key: the mating move); a
    /// long one is told by its length alone.
    AllowsMate { moves: u32, back_rank: bool, line: Option<LineRef> },
    /// The best move mated by force; the move played does not.
    MissedMate { moves: u32, back_rank: bool, line: Option<LineRef> },
    /// The move played lets an opponent's pawn promote (`pawn`: where it stands at the start
    /// of the line, `square`: where it promotes).
    AllowsPromotion { pawn: PieceAt, square: String, line: LineRef },
    /// The best move led to a promotion; the move played does not.
    MissedPromotion { pawn: PieceAt, square: String, line: LineRef },
    /// The move played loses `piece` along the opponent's best reply line. `amount` (pawns) and
    /// `trade`: what the line wins on balance from its start, so every fact about the same line
    /// tells the same; `trade` is absent when the pieces do not add up to the amount.
    /// `already`: the piece could be taken before the move as well; the move did not deal with
    /// it.
    LosesMaterial { amount: i32, trade: Option<Trade>, piece: PieceAt, motif: Option<Motif>, already: bool, line: LineRef },
    /// The best move won `piece`, which the move played leaves on the board.
    MissedMaterial { amount: i32, trade: Option<Trade>, piece: PieceAt, motif: Option<Motif>, line: LineRef },
    /// Nothing concrete proven: how the evaluation changed, from White's point of view like the
    /// evaluation bar. For a good move: `played` is the evaluation after it.
    EvalSwing { best: Score, played: Score },

    // Why a good move (Brilliant, Great) works. Their lines start with the move itself.
    /// The move forces mate in `moves` (counting the move itself).
    Mates { moves: u32, back_rank: bool, line: Option<LineRef> },
    /// The move gives up `piece` (Brilliant; where it stands after the move); `line.key`: the
    /// capture that takes it.
    Sacrifice { piece: PieceAt, line: LineRef },
    /// The move takes back `piece`, which had just taken on that square (Great: the only move
    /// that does not fall behind).
    TakesBack { piece: PieceAt, line: LineRef },
    /// The move wins `piece` along the line (`amount`: material won on balance, in pawns;
    /// `back`: the mover was behind before and this only evens it out).
    WinsMaterial { amount: i32, trade: Option<Trade>, piece: PieceAt, motif: Option<Motif>, back: bool, line: LineRef },
    /// The line ends in a draw: `how` is `stalemate` or `material` (not enough left to mate);
    /// `line.key`: the move that ends it.
    Draws { how: &'static str, line: LineRef },
    /// The move lets the mover's `pawn` promote on `square`.
    Promotes { pawn: PieceAt, square: String, line: LineRef },
    /// No tactic explains it all: how the structure at the end of the line played differs from
    /// the end of the best line, for the side that moved (`side`). Less certain than the rest.
    Positional { side: &'static str, hints: Vec<Hint> },
    /// Great: the only good move. `line`: the next best move and its line, key at the move
    /// that punishes it; `reason`: what goes wrong after it (allows mate, a promotion, loses
    /// material; on the same line), if proven. `best`, `second`: evaluations from White's
    /// point of view.
    OnlyMove { line: LineRef, reason: Option<Box<Fact>>, best: Score, second: Score },
}

/// What a move is explained from.
pub struct Input<'a> {
    /// Position before the move; the mover is to move.
    pub before: &'a Chess,
    /// Half-move number of the move (1 = White's first move).
    pub ply: u32,
    /// The move played (UCI).
    pub played: &'a str,
    /// The move before it, to tell a recapture from a win.
    pub previous: Option<Move>,
    pub class: MoveClass,
    /// Engine lines before the move (MultiPV, best first; the mover's point of view).
    pub lines_before: &'a [Line],
    /// Engine lines after the move (the opponent's point of view).
    pub lines_after: &'a [Line],
}

/// The facts about a move, most important first: a mate, else what the move loses and what it
/// missed (a Miss puts the missed chance first), else the change of the evaluation. Empty only
/// when the move cannot be played or mates.
pub fn explain(input: &Input<'_>) -> Vec<Fact> {
    let Some(played) = parse(input.before, input.played) else { return Vec::new() };
    let mut after = input.before.clone();
    after.play_unchecked(played);
    if after.is_checkmate() {
        return Vec::new();
    }
    let mover = input.before.turn();
    let best = input.lines_before.first();
    let reply = input.lines_after.first();

    // The best line replaces the move played; the reply line follows it.
    let best_walk = best.map(|l| Walk::new(input.before, &l.pv, input.ply)).unwrap_or_else(|| Walk::empty(input.before, input.ply));
    let played_walk = reply.map(|l| Walk::new(&after, &l.pv, input.ply + 1)).unwrap_or_else(|| Walk::empty(&after, input.ply + 1));
    let same = best.and_then(|l| l.pv.first()).and_then(|u| parse(input.before, u)) == Some(played);

    // Mate. Allowing one is the whole story.
    let mate_in = |l: Option<&Line>| match l.map(|l| l.score) {
        Some(Score::Mate(n)) if n > 0 => Some(n as u32),
        _ => None,
    };
    let mated_anyway = matches!(best.map(|l| l.score), Some(Score::Mate(n)) if n < 0);
    if let Some(n) = mate_in(reply)
        && !mated_anyway
    {
        return vec![Fact::AllowsMate { moves: n, back_rank: played_walk.back_rank_mate(), line: played_walk.mate_line(n) }];
    }
    let mut facts = Vec::new();
    let best_mate = mate_in(best);
    // The move played keeps a mate if the opponent is still mated after it.
    let keeps_mate = matches!(reply.map(|l| l.score), Some(Score::Mate(n)) if n < 0);
    if let Some(n) = best_mate
        && !keeps_mate
        && !same
    {
        facts.push(Fact::MissedMate { moves: n, back_rank: best_walk.back_rank_mate(), line: best_walk.mate_line(n) });
    }

    // Material: settled balance at the end of each line, from the mover's point of view. The
    // count can run past what the evaluation says (compensation, a piece lost in any case
    // beyond the horizon), so the evaluation caps it, and a small drop names no material.
    let start = balance(input.before, mover);
    let change_played = played_walk.settled(mover) - start;
    let change_best = if same { change_played } else { best_walk.settled(mover) - start };
    let drop = match (best.map(|l| l.score), reply.map(|l| l.score)) {
        (Some(Score::Cp(b)), Some(Score::Cp(r))) => Some(b + r),
        _ => None,
    };
    let lost = match drop {
        Some(d) if d < MATERIAL_DROP => 0,
        Some(d) => (change_best - change_played).min((d as f64 / 100.0).round() as i32 + 1),
        None => change_best - change_played,
    };
    let promotes = drop.is_none_or(|d| d >= PROMOTION_DROP);
    let promotion_square = |w: &Walk, i: usize| w.moves[i].to().to_string();
    let promoting_pawn = |w: &Walk, i: usize| w.promoting_pawn(i);

    // Longer lines, read only for a pin that breaks.
    let played_long = reply.map(|l| Walk::with_limit(&after, &l.pv, input.ply + 1, motifs::PIN_BREAKS_MAX));
    let best_long = best.filter(|_| !same).map(|l| Walk::with_limit(input.before, &l.pv, input.ply, motifs::PIN_BREAKS_MAX));

    // Each candidate fact with the material it names (pawns).
    let mut loss: Option<(Fact, i32)> = None;
    let theirs = motifs::promotion(&played_walk, !mover);
    if let Some(i) = theirs
        && promotes
        && motifs::promotion(&best_walk, !mover).is_none()
    {
        loss = Some((Fact::AllowsPromotion { pawn: promoting_pawn(&played_walk, i), square: promotion_square(&played_walk, i), line: played_walk.line_ref(i, None) }, 9));
    } else if lost >= 1
        && change_played <= -1
        && let Some((w, walk)) = motifs::win(&played_walk, !mover, &motifs::captures(&best_walk, !mover), Some(lost))
            .map(|w| (w, &played_walk))
            .or_else(|| played_long.as_ref().and_then(|l| motifs::pin_breaks(l, !mover).map(|w| (w, l))))
    {
        let v = value_of(&w.piece);
        let already = w.motif.as_ref().is_none_or(|m| matches!(m, Motif::Hanging { .. })) && en_prise_before(input.before, played, w.square);
        let line = walk.line_ref(w.capture, w.motif_at);
        let (amount, trade) = walk.gain(!mover);
        loss = Some((Fact::LosesMaterial { amount, trade, piece: w.piece, motif: w.motif.map(|m| m.moved_from(played)), already, line }, v));
    }

    let mut missed: Option<(Fact, i32)> = None;
    let ours = motifs::promotion(&best_walk, mover);
    if best_mate.is_none() {
        if let Some(i) = ours
            && promotes
            && !played.is_promotion()
            && motifs::promotion(&played_walk, mover).is_none()
        {
            missed = Some((Fact::MissedPromotion { pawn: promoting_pawn(&best_walk, i), square: promotion_square(&best_walk, i), line: best_walk.line_ref(i, None) }, 9));
        } else if lost >= 1 && change_best >= 1 {
            let mut also = motifs::captures(&played_walk, mover);
            also.extend(played.capture().map(|r| (r, played.to())));
            if let Some((w, walk)) = motifs::win(&best_walk, mover, &also, Some(lost.min(change_best)))
                .map(|w| (w, &best_walk))
                .or_else(|| best_long.as_ref().and_then(|l| motifs::pin_breaks(l, mover).map(|w| (w, l))))
            {
                let v = value_of(&w.piece);
                let line = walk.line_ref(w.capture, w.motif_at);
                let (amount, trade) = walk.gain(mover);
                missed = Some((Fact::MissedMaterial { amount, trade, piece: w.piece, motif: w.motif, line }, v));
            }
        }
    }
    // The named material must explain a fair part of the drop (a pawn does not explain a lost
    // game): 40 % alone, or together with the other fact, each then at least 20 %.
    let share = |v: i32, part: i32| drop.is_none_or(|d| v * 100 * 10 >= d * part);
    let both = loss.as_ref().zip(missed.as_ref()).is_some_and(|((_, a), (_, b))| share(a + b, 4) && share(*a, 2) && share(*b, 2));
    let keep = |f: Option<(Fact, i32)>| f.filter(|(_, v)| both || share(*v, 4)).map(|(f, _)| f);
    // A Miss is about the chance left unused: that comes first.
    let miss = input.class == MoveClass::Miss;
    // A named tactic too small for the drop is still worth telling, as part of it.
    let part = if miss { [&missed, &loss] } else { [&loss, &missed] }.into_iter().flatten().map(|(f, _)| f).find(|f| named_motif(f)).cloned();
    let (loss, missed) = (keep(loss), keep(missed));
    let pair = if miss { [missed, loss] } else { [loss, missed] };
    facts.extend(pair.into_iter().flatten());
    facts.truncate(2);

    if facts.is_empty()
        && let (Some(b), Some(r)) = (best, reply)
    {
        let white = |s: Score| if mover == Color::White { s } else { negate(s) };
        // With a tactic first, the evaluation tells how much more there is.
        facts.extend(part);
        facts.push(Fact::EvalSwing { best: white(b.score), played: white(negate(r.score)) });
        // And the structure, as far as it differs.
        if !same && !played_walk.moves.is_empty() && !best_walk.moves.is_empty() {
            let hints = position::hints(&played_walk.end, &best_walk.end, mover);
            if !hints.is_empty() {
                facts.push(Fact::Positional { side: if mover == Color::White { "white" } else { "black" }, hints });
            }
        }
    }
    facts
}

/// A material fact with a named tactic behind it (not a piece simply left hanging).
fn named_motif(f: &Fact) -> bool {
    matches!(f, Fact::LosesMaterial { motif: Some(m), .. } | Fact::MissedMaterial { motif: Some(m), .. } if !matches!(m, Motif::Hanging { .. }))
}

/// The classes that get an explanation of what goes wrong.
pub const EXPLAINED: [MoveClass; 4] = [MoveClass::Inaccuracy, MoveClass::Mistake, MoveClass::Miss, MoveClass::Blunder];

/// The classes that get an explanation of why the move works.
pub const PRAISED: [MoveClass; 2] = [MoveClass::Brilliant, MoveClass::Great];

/// The facts about a move of any explained class: what goes wrong, or why it works.
pub fn explain_move(input: &Input<'_>) -> Vec<Fact> {
    if PRAISED.contains(&input.class) { good::explain_good(input) } else { explain(input) }
}

/// The facts about one move of a game.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MoveFacts {
    /// 1 = White's first move.
    pub ply: u32,
    pub facts: Vec<Fact>,
}

/// The facts about every move of an analyzed game whose class is in [`EXPLAINED`] or
/// [`PRAISED`]. `moves`:
/// the game's moves (UCI); `lines`: the stored engine lines per position (0 = start).
pub fn explain_game(initial_fen: Option<&str>, chess960: bool, moves: &[String], review: &Review, lines: &[Vec<Line>]) -> Vec<MoveFacts> {
    let Some((mut pos, _)) = crate::review::play_line(initial_fen, chess960, &[]) else { return Vec::new() };
    let mut out = Vec::new();
    let mut previous = None;
    for (i, uci) in moves.iter().enumerate() {
        let ply = i as u32 + 1;
        if let Some(class) = review.moves.get(i).map(|m| m.class).filter(|c| EXPLAINED.contains(c) || PRAISED.contains(c)) {
            let facts = explain_move(&Input {
                before: &pos,
                ply,
                played: uci,
                previous,
                class,
                lines_before: lines.get(i).map_or(&[], |l| l.as_slice()),
                lines_after: lines.get(i + 1).map_or(&[], |l| l.as_slice()),
            });
            out.push(MoveFacts { ply, facts });
        }
        let Some(m) = parse(&pos, uci) else { break };
        pos.play_unchecked(m);
        previous = Some(m);
    }
    out
}

/// Longest forced mate whose line is shown; a longer one is told by its length.
pub const MATE_LINE_MAX: u32 = 5;

/// Smallest drop of the evaluation (centipawns) that a promotion fact explains.
pub const PROMOTION_DROP: i32 = 200;

pub(super) fn value_of(p: &PieceAt) -> i32 {
    match p.piece {
        "pawn" => 1,
        "knight" | "bishop" => 3,
        "rook" => 5,
        "queen" => 9,
        _ => 0,
    }
}

/// The opponent could already win the piece on `square` before the move (it stood there, and
/// a capture of it won material), and the move did not move it.
fn en_prise_before(before: &Chess, played: Move, square: Square) -> bool {
    let b = before.board();
    if played.from() == Some(square) || played.to() == square || b.piece_at(square).is_none() {
        return false;
    }
    let them = !before.turn();
    b.attacks_to(square, them, b.occupied()).into_iter().filter(|&from| b.color_at(from) == Some(them)).any(|from| see(b, from, square) > 0)
}

pub(crate) fn negate(s: Score) -> Score {
    match s {
        Score::Cp(c) => Score::Cp(-c),
        Score::Mate(n) => Score::Mate(-n),
    }
}

/// A UCI move in `pos`; both castling notations are accepted.
pub(crate) fn parse(pos: &Chess, uci: &str) -> Option<Move> {
    uci.parse::<UciMove>().ok()?.to_move(pos).ok()
}

/// Material of `color` minus the opponent's, in pawns.
pub fn balance(pos: &Chess, color: Color) -> i32 {
    let b = pos.board();
    let side = |c: Color| -> i32 { b.by_color(c).into_iter().filter_map(|sq| b.role_at(sq)).map(value).sum() };
    side(color) - side(!color)
}

/// A line played out from a position: the positions before each move, the moves, their SAN.
pub(crate) struct Walk {
    pub positions: Vec<Chess>,
    pub moves: Vec<Move>,
    pub san: Vec<String>,
    pub uci: Vec<String>,
    pub end: Chess,
    pub from_ply: u32,
}

impl Walk {
    fn empty(pos: &Chess, from_ply: u32) -> Self {
        Self { positions: Vec::new(), moves: Vec::new(), san: Vec::new(), uci: Vec::new(), end: pos.clone(), from_ply }
    }

    /// Plays up to [`LOOKAHEAD`] moves of `pv`; stops at the first illegal move or the end
    /// of the game.
    pub fn new(pos: &Chess, pv: &[String], from_ply: u32) -> Self {
        Self::with_limit(pos, pv, from_ply, LOOKAHEAD)
    }

    /// Plays up to `limit` moves of `pv`.
    pub fn with_limit(pos: &Chess, pv: &[String], from_ply: u32, limit: usize) -> Self {
        let mut walk = Self::empty(pos, from_ply);
        let mut p = pos.clone();
        for uci in pv.iter().take(limit) {
            if p.is_game_over() {
                break;
            }
            let Some(m) = parse(&p, uci) else { break };
            walk.positions.push(p.clone());
            walk.moves.push(m);
            walk.uci.push(uci.clone());
            walk.san.push(SanPlus::from_move_and_play_unchecked(&mut p, m).to_string());
        }
        walk.end = p;
        walk
    }

    /// The position after move `i`.
    pub fn after(&self, i: usize) -> &Chess {
        self.positions.get(i + 1).unwrap_or(&self.end)
    }

    /// The pawn promoting at `i`, where it stands at the start of the line (its moves followed
    /// back).
    pub fn promoting_pawn(&self, i: usize) -> PieceAt {
        let mut square = self.moves[i].from().unwrap_or(self.moves[i].to());
        for j in (0..i).rev().skip(1).step_by(2) {
            if self.moves[j].to() == square && self.moves[j].role() == Role::Pawn {
                square = self.moves[j].from().unwrap_or(square);
            }
        }
        PieceAt::new(Role::Pawn, self.positions[i].turn(), square)
    }

    /// The line of a forced mate in `n`, if it is short and the line plays it out (key: the
    /// mating move).
    pub fn mate_line(&self, n: u32) -> Option<LineRef> {
        (n <= MATE_LINE_MAX && self.end.is_checkmate() && !self.moves.is_empty()).then(|| self.line_ref(self.moves.len() - 1, None))
    }

    /// Where the piece on `square` before move `i` stood before move `from` (its moves in the
    /// line followed back).
    pub fn origin(&self, i: usize, square: Square, from: usize) -> Square {
        let color = self.positions[i].board().color_at(square);
        let mut sq = square;
        for j in (from..i).rev() {
            if self.positions[j].turn() == color.unwrap_or(Color::White) && self.moves[j].to() == sq {
                sq = self.moves[j].from().unwrap_or(sq);
            }
        }
        sq
    }

    pub fn line_ref(&self, key: usize, motif: Option<usize>) -> LineRef {
        LineRef { from_ply: self.from_ply, san: self.san.clone(), uci: self.uci.clone(), key: key.min(self.san.len().saturating_sub(1)), motif }
    }

    /// Material balance at the end, with a pending capture played out (static exchange): the
    /// side to move takes the best winning capture, if there is one.
    pub fn settled(&self, color: Color) -> i32 {
        let mut b = balance(&self.end, color);
        if let Some((_, _, gain)) = self.pending() {
            if self.end.turn() == color { b += gain } else { b -= gain }
        }
        b
    }

    /// The best winning capture at the end of the line, if any: from, to, material won.
    fn pending(&self) -> Option<(Square, Square, i32)> {
        let end = &self.end;
        if end.is_game_over() {
            return None;
        }
        end.capture_moves()
            .iter()
            .filter_map(|m| m.from().map(|from| (from, m.to(), see(end.board(), from, m.to()))))
            .max_by_key(|&(_, _, g)| g)
            .filter(|&(_, _, g)| g > 0)
    }

    /// What `winner` wins along the line on balance, from its start, and the trade behind it:
    /// the captures of the line, and a recapture pending at its end on the square of its last
    /// capture (an exchange the line stops in the middle of). Other captures at the end are
    /// not counted, since the line does not show them. When the pieces do not add up to at
    /// least a pawn: the settled balance, without a trade.
    pub fn gain(&self, winner: Color) -> (i32, Option<Trade>) {
        let start = balance(self.positions.first().unwrap_or(&self.end), winner);
        let settled = self.settled(winner) - start;
        let mut won: Vec<(usize, PieceAt)> = Vec::new();
        let mut gave: Vec<(usize, PieceAt)> = Vec::new();
        for (i, m) in self.moves.iter().enumerate() {
            let Some(role) = m.capture() else { continue };
            let mover = self.positions[i].turn();
            let taken = PieceAt::new(role, !mover, m.to());
            if mover == winner { won.push((i, taken)) } else { gave.push((i, taken)) }
        }
        let mut clean = true;
        let last = self.moves.iter().rev().find(|m| m.is_capture()).map(|m| m.to());
        if let Some((from, to, g)) = self.pending().filter(|&(_, to, _)| Some(to) == last) {
            let board = self.end.board();
            let mover = self.end.turn();
            let side = |c: Color, w: &mut Vec<(usize, PieceAt)>, x: &mut Vec<(usize, PieceAt)>, p: PieceAt| if c == winner { w.push((usize::MAX, p)) } else { x.push((usize::MAX, p)) };
            if let (Some(role), Some(by)) = (board.role_at(to), board.role_at(from)) {
                side(mover, &mut won, &mut gave, PieceAt::new(role, !mover, to));
                if g < value(role) {
                    // Taken back: the piece that took it is the price, if that is what it costs.
                    clean = value(role) - g == value(by);
                    side(!mover, &mut won, &mut gave, PieceAt::new(by, mover, to));
                }
            }
        }
        // Equal trades cancel: each piece given takes out the nearest piece won of equal value.
        // A pair of different pieces (a knight for a bishop) stays in the trade, so the sentence
        // says it, unless a kind of piece then changes hands both ways (an ordinary exchange)
        // or the trade would name more than four pieces: then the pair cancels too.
        let mut kept_gave = Vec::new();
        let (mut odd_won, mut odd_gave) = (Vec::new(), Vec::new());
        for (j, g) in gave {
            let v = value_of(&g);
            match won.iter().enumerate().filter(|(_, (_, w))| value_of(w) == v).min_by_key(|(_, (i, _))| i.abs_diff(j)).map(|(p, _)| p) {
                Some(p) => {
                    let (i, w) = won.remove(p);
                    if w.piece != g.piece {
                        odd_won.push((i, w));
                        odd_gave.push(g);
                    }
                }
                None => kept_gave.push(g),
            }
        }
        let both_ways = won.iter().chain(&odd_won).any(|(_, w)| kept_gave.iter().chain(&odd_gave).any(|g| g.piece == w.piece));
        let short = won.len() + odd_won.len() + kept_gave.len() + odd_gave.len() <= 4;
        if !both_ways && short {
            won.extend(odd_won);
            won.sort_by_key(|&(i, _)| i);
            kept_gave.extend(odd_gave);
        }
        let won: Vec<PieceAt> = won.into_iter().map(|(_, p)| p).collect();
        let sum = won.iter().map(value_of).sum::<i32>() - kept_gave.iter().map(value_of).sum::<i32>();
        if clean && sum >= 1 { (sum, Some(Trade { won, gave: kept_gave })) } else { (settled, None) }
    }

    /// The line ends in a back-rank mate: the king is mated on its first rank by a rook or
    /// queen on that rank, and its own pieces block every square in front of it.
    pub fn back_rank_mate(&self) -> bool {
        let end = &self.end;
        if !end.is_checkmate() {
            return false;
        }
        let mated = end.turn();
        let board = end.board();
        let Some(king) = board.king_of(mated) else { return false };
        let back = mated.relative_rank(Rank::First);
        let front = attacks::king_attacks(king) & Bitboard::from_rank(mated.relative_rank(Rank::Second));
        king.rank() == back
            && end.checkers().into_iter().all(|sq| sq.rank() == back && matches!(board.role_at(sq), Some(Role::Rook | Role::Queen)))
            && front.into_iter().all(|sq| board.color_at(sq) == Some(mated))
    }
}

/// The piece on `square`, for facts.
pub(crate) fn piece_at(pos: &Chess, square: Square) -> Option<PieceAt> {
    PieceAt::of(pos, square)
}
