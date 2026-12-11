//! Puzzles from the user's own games: which positions are candidates, and the rules that
//! turn engine searches into a solution. The searches themselves run elsewhere
//! (`luft-analysis`); [`Builder`] asks for them one by one and is fed the lines.
//!
//! The structure follows the idea of lichess-puzzler (ideas only, no code): the solution is a
//! line, every move of the solver must be the only good one (checked with MultiPV 2), the
//! opponent's replies are the engine's best moves, and the line ends with a solver move. The
//! scale is our expected points from the rating-free Lichess curve, so puzzles do not depend
//! on the analysis settings or a rating.

use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, Position, Role};

use crate::{
    explain::{self, Fact, Input, Walk, motifs, negate, parse},
    game::Side,
    review::{ExpectedPoints, LichessCurve, Line, MoveClass, Phase, Review},
    uci::Score,
};

/// Bumped when the rules change: games are scanned again.
pub const GENERATOR_VERSION: u32 = 3;

/// Expected points the next best move must lose for the solver's move to be the only good one;
/// a move losing less is as good as the solution.
pub const UNIQUE: f64 = 0.25;

/// The same for the stored (shallower) lines that pick the candidates.
pub const PRESELECT: f64 = 0.2;

/// A winning position: at least this (centipawns, solver's view) or a mate.
pub const WIN_CP: i32 = 200;

/// A defensive puzzle holds a position of at least this.
pub const HOLD_MIN_CP: i32 = -150;

/// Already won before the opponent's previous move: not a puzzle (unless it is a mate).
pub const ALREADY_WON_CP: i32 = 300;

/// A win without mate must end at least this high, or win [`CLEAR_GAIN`] in material.
pub const CLEAR_WIN_CP: i32 = 400;
pub const CLEAR_GAIN: i32 = 2;

/// A one-mover wins (or its next best move loses) at least a piece.
pub const ONE_MOVER_GAIN: i32 = 3;

/// A one-mover that wins less still counts when the gap is large and the explanation proves why:
/// at least this after the move (or a mate) while the next best move does not win (Win), or the
/// next best move at this much or worse (Hold).
pub const ONE_MOVER_CLEAR_CP: i32 = 300;

/// Longest solution, in solver moves.
pub const MAX_SOLVER_MOVES: usize = 6;

/// Half-moves of a line read for material and motifs.
const READ_LIMIT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Find the move that wins.
    Win,
    /// Find the only move that holds.
    Hold,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Win => "win",
            Kind::Hold => "hold",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "win" => Some(Kind::Win),
            "hold" => Some(Kind::Hold),
            _ => None,
        }
    }
}

/// A position of the game that may become a puzzle.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// Position index in the game (0 = start); the user's move from it was the mistake.
    pub index: usize,
    pub phase: Phase,
}

/// A position as repetitions and duplicate puzzles count it: the FEN without the move counters.
pub fn position_key(pos: &Chess) -> String {
    let fen = shakmaty::fen::Fen::from_position(pos, shakmaty::EnPassantMode::Legal).to_string();
    fen.splitn(5, ' ').take(4).collect::<Vec<_>>().join(" ")
}

/// The material on the board, e.g. `KRvKP` (White first): one game gives one puzzle per phase
/// and material.
pub fn material_key(pos: &Chess) -> String {
    let board = pos.board();
    let side = |c: Color| -> String {
        [Role::King, Role::Queen, Role::Rook, Role::Bishop, Role::Knight, Role::Pawn]
            .iter()
            .map(|&r| r.upper_char().to_string().repeat((board.by_role(r) & board.by_color(c)).count()))
            .collect()
    };
    format!("{}v{}", side(Color::White), side(Color::Black))
}

/// Expected points of a score (solver's view), rating-free.
pub fn ep(score: Score) -> f64 {
    LichessCurve.ep(score, None)
}

fn is_win(score: Score) -> bool {
    match score {
        Score::Cp(cp) => cp >= WIN_CP,
        Score::Mate(n) => n > 0,
    }
}

fn holds(score: Score) -> bool {
    match score {
        Score::Cp(cp) => cp >= HOLD_MIN_CP,
        Score::Mate(n) => n > 0,
    }
}

/// The kind of puzzle a position with this best score gives, if any.
fn kind_of(best: Score) -> Option<Kind> {
    if is_win(best) {
        Some(Kind::Win)
    } else if holds(best) {
        Some(Kind::Hold)
    } else {
        None
    }
}

/// Whether the best move is the only good one: the next best loses at least `margin`; a mate
/// is only unique when the next best move does not mate as well (several mates in one are all
/// solutions, so they do not count against it).
fn unique(best: &Line, second: Option<&Line>, margin: f64) -> bool {
    let Some(second) = second else { return true };
    match (best.score, second.score) {
        (Score::Mate(1), Score::Mate(1)) => true,
        (_, Score::Mate(m)) if m > 0 => false,
        (b, s) => ep(b) - ep(s) >= margin,
    }
}

/// The candidates of a game: the positions before the user's Mistakes, Blunders and Misses
/// whose stored lines show one clearly best move that wins or holds.
/// Whether a move tried instead of the solution move is as good (an equally good move is
/// never marked wrong): it still wins (Win) or holds (Hold), and loses less than [`UNIQUE`]
/// expected points against the solution move. Scores from the solver's view, from one search.
pub fn as_good(kind: Kind, solution: Score, tried: Score) -> bool {
    let keeps = match kind {
        Kind::Win => is_win(tried),
        Kind::Hold => holds(tried),
    };
    keeps && ep(solution) - ep(tried) < UNIQUE
}

pub fn candidates(review: &Review, lines: &[Vec<Line>], user: Side) -> Vec<Candidate> {
    review
        .moves
        .iter()
        .filter(|m| m.color == user && matches!(m.class, MoveClass::Mistake | MoveClass::Blunder | MoveClass::Miss))
        .filter_map(|m| {
            let index = m.ply as usize - 1;
            let ls = lines.get(index)?;
            let best = ls.first()?;
            kind_of(best.score)?;
            if ls.len() < 2 || !unique(best, ls.get(1), PRESELECT) {
                return None;
            }
            // Won before the opponent's last move already: nothing to find.
            let before = index.checked_sub(1).and_then(|i| lines.get(i)).and_then(|l| l.first()).map(|l| l.score.flip());
            if !matches!(best.score, Score::Mate(n) if n > 0) && matches!(before, Some(Score::Cp(cp)) if cp > ALREADY_WON_CP) {
                return None;
            }
            Some(Candidate { index, phase: m.phase })
        })
        .collect()
}

/// The search a builder needs next, from the position after the game's moves up to the
/// candidate and [`Builder::moves`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The solver to move: MultiPV 2, full nodes.
    Solver,
    /// The opponent to move: its best reply, MultiPV 1, half the nodes.
    Reply,
}

/// Why a candidate did not become a puzzle (for the report).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rejected {
    FewMoves,
    NotWinningOrHolding,
    NotUnique,
    OneMoverTooSmall,
    WinTooSmall,
    /// No proven reason, and the material is won only after the solution ends.
    NoReason,
    /// The same phase and material as an earlier puzzle of the game.
    Duplicate,
}

/// A verified puzzle.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Puzzle {
    pub kind: Kind,
    /// UCI moves from the start position: solver, reply, solver, …, ending with a solver move.
    pub solution: Vec<String>,
    /// Motifs on the line (the explanations' names, Lichess themes where they exist) plus mate themes.
    pub themes: Vec<String>,
    /// The deeper search's score of the first move (solver's view).
    pub score: Score,
    /// The score after the last solver move (solver's view).
    pub end_score: Score,
    /// Why the first move works, proven by the move explanation on the deeper search's lines:
    /// a mate, a promotion or a piece or more won (Win), or what goes wrong after the next best move
    /// (Hold). Shown after solving; `None` when nothing is proven.
    pub reason: Option<Fact>,
}

/// Builds the solution of one candidate from the searches it asks for.
#[derive(Clone)]
pub struct Builder {
    start: Chess,
    pos: Chess,
    solver: Color,
    kind: Option<Kind>,
    moves: Vec<String>,
    /// The best line found for each solver move (from its position).
    solver_lines: Vec<Line>,
    /// The best and next best line at the first solver move.
    first_best: Option<Line>,
    first_second: Option<Line>,
    /// Where the opponent's last reply went (a solver move taking there only recaptures).
    reply_to: Option<shakmaty::Square>,
    done: bool,
    rejected: Option<Rejected>,
}

impl Builder {
    pub fn new(start: Chess) -> Self {
        let solver = start.turn();
        let enough = start.legal_moves().len() >= 2;
        Self {
            pos: start.clone(),
            start,
            solver,
            kind: None,
            moves: Vec::new(),
            solver_lines: Vec::new(),
            first_best: None,
            first_second: None,
            reply_to: None,
            done: !enough,
            rejected: (!enough).then_some(Rejected::FewMoves),
        }
    }

    /// The best and next best line of the first solver move, once searched (for reports).
    pub fn first_lines(&self) -> (Option<&Line>, Option<&Line>) {
        (self.solver_lines.first().or(self.first_best.as_ref()), self.first_second.as_ref())
    }

    /// The moves of the solution so far (to put after the game's moves for the next search).
    pub fn moves(&self) -> &[String] {
        &self.moves
    }

    /// The next search, `None` when the builder is done.
    pub fn request(&self) -> Option<Request> {
        if self.done {
            None
        } else if self.pos.turn() == self.solver {
            Some(Request::Solver)
        } else {
            Some(Request::Reply)
        }
    }

    /// The lines of the requested search (best first, scores from the side to move's view).
    pub fn feed(&mut self, lines: &[Line]) {
        match self.request() {
            Some(Request::Solver) => self.feed_solver(lines),
            Some(Request::Reply) => self.feed_reply(lines),
            None => {}
        }
    }

    fn stop(&mut self, why: Option<Rejected>) {
        self.done = true;
        if self.solver_lines.is_empty() {
            self.rejected = why;
        }
    }

    fn feed_solver(&mut self, lines: &[Line]) {
        let Some(best) = lines.first().filter(|l| !l.pv.is_empty()) else { return self.stop(Some(Rejected::FewMoves)) };
        let second = lines.get(1);
        let first = self.solver_lines.is_empty();
        if first {
            self.first_best = Some(best.clone());
            self.first_second = second.cloned();
            match kind_of(best.score) {
                Some(k) => self.kind = Some(k),
                None => return self.stop(Some(Rejected::NotWinningOrHolding)),
            }
        }
        let keeps = match self.kind {
            Some(Kind::Win) => is_win(best.score),
            _ => holds(best.score),
        };
        if !keeps {
            return self.stop(Some(Rejected::NotWinningOrHolding));
        }
        if !unique(best, second, UNIQUE) {
            return self.stop(Some(Rejected::NotUnique));
        }
        let Some(m) = parse(&self.pos, &best.pv[0]) else { return self.stop(Some(Rejected::FewMoves)) };
        // A later solver move that only takes back on the square the reply went to ends the
        // solution before it.
        if !first && m.is_capture() && Some(m.to()) == self.reply_to {
            self.done = true;
            return;
        }
        self.pos.play_unchecked(m);
        self.moves.push(best.pv[0].clone());
        self.solver_lines.push(best.clone());
        if self.pos.is_game_over() || self.solver_lines.len() >= MAX_SOLVER_MOVES {
            self.done = true;
        }
    }

    fn feed_reply(&mut self, lines: &[Line]) {
        let Some(m) = lines.first().and_then(|l| l.pv.first()).and_then(|u| parse(&self.pos, u).map(|m| (u.clone(), m))) else {
            self.done = true;
            return;
        };
        self.reply_to = Some(m.1.to());
        self.pos.play_unchecked(m.1);
        self.moves.push(m.0);
        if self.pos.is_game_over() {
            self.done = true;
        }
    }

    /// The puzzle, or why there is none.
    pub fn finish(mut self) -> Result<Puzzle, Rejected> {
        if let Some(why) = self.rejected {
            return Err(why);
        }
        // End with a solver move.
        if self.moves.len().is_multiple_of(2) {
            self.moves.pop();
        }
        let solver_moves = self.moves.len().div_ceil(2);
        let (Some(kind), Some(first), Some(last)) = (self.kind, self.solver_lines.first(), self.solver_lines.get(solver_moves.wrapping_sub(1))) else {
            return Err(Rejected::NotUnique);
        };
        // The whole line: the solution, then the engine's line after its last solver move.
        let mut full: Vec<String> = self.moves[..self.moves.len() - 1].to_vec();
        full.extend(last.pv.iter().cloned());
        let walk = Walk::with_limit(&self.start, &full, 1, READ_LIMIT.max(self.moves.len()));
        let (gain, _) = walk.gain(self.solver);
        // A mate the solution plays out (a longer one cut off counts like any winning line).
        let mate = {
            let mut p = self.start.clone();
            self.moves.iter().all(|u| parse(&p, u).map(|m| p.play_unchecked(m)).is_some()) && p.is_checkmate()
        };
        let reason = self.reason(kind);
        // A one-mover winning less than a piece: only with a large gap and a proven reason.
        let clear = |s: Option<&Line>| {
            let second = s.map(|l| l.score);
            match kind {
                Kind::Win => {
                    (matches!(first.score, Score::Mate(n) if n > 0) || matches!(first.score, Score::Cp(cp) if cp >= ONE_MOVER_CLEAR_CP)) && second.is_none_or(|s| !is_win(s))
                }
                Kind::Hold => second.is_some_and(|s| matches!(s, Score::Mate(n) if n < 0) || matches!(s, Score::Cp(cp) if cp <= -ONE_MOVER_CLEAR_CP)),
            }
        };
        // A one-move win needs a strong reason: mate, promotion or a piece or more.
        let strong = match &reason {
            Some(Fact::Mates { .. } | Fact::Promotes { .. }) => true,
            Some(Fact::WinsMaterial { amount, .. }) => *amount >= ONE_MOVER_GAIN,
            Some(_) => kind == Kind::Hold,
            None => false,
        };
        let explained = strong && clear(self.first_second.as_ref());
        // Without a proven reason the material must be won within the solution itself, not
        // only further along the engine's line.
        let line_gain = gain;
        let gain = if reason.is_some() { gain } else { Walk::with_limit(&self.start, &self.moves, 1, self.moves.len()).gain(self.solver).0 };
        let clear_end = matches!(last.score, Score::Cp(cp) if cp >= CLEAR_WIN_CP) || matches!(last.score, Score::Mate(n) if n > 0);
        match kind {
            Kind::Win if mate => {}
            Kind::Win if solver_moves == 1 => {
                if gain < ONE_MOVER_GAIN && !explained {
                    // Material only beyond the solution: the reason is missing, not the size.
                    return Err(if reason.is_none() && line_gain >= ONE_MOVER_GAIN { Rejected::NoReason } else { Rejected::OneMoverTooSmall });
                }
            }
            Kind::Win if reason.is_none() && gain < CLEAR_GAIN => return Err(Rejected::NoReason),
            Kind::Win if gain < CLEAR_GAIN && !clear_end => return Err(Rejected::WinTooSmall),
            Kind::Win => {}
            Kind::Hold => {
                // The next best move loses a piece or more or gets mated, or the explanation
                // proves what goes wrong after it.
                let lost = self.first_second.as_ref().is_some_and(|s| {
                    matches!(s.score, Score::Mate(n) if n < 0) || Walk::with_limit(&self.start, &s.pv, 1, READ_LIMIT).gain(!self.solver).0 >= ONE_MOVER_GAIN
                });
                if !lost && !explained {
                    return Err(Rejected::OneMoverTooSmall);
                }
            }
        }
        let themes = themes(&self.start, &self.moves, &walk, self.solver, first.score, kind);
        Ok(Puzzle { kind, solution: self.moves, themes, score: first.score, end_score: last.score, reason })
    }

    /// The move explanation of the first move as a good one (as for a Great move), on the deeper
    /// search's best and next best line: what it wins (Win) or what the next best move runs
    /// into (Hold). Only proven facts; the evaluation alone or the structure is no reason.
    fn reason(&self, kind: Kind) -> Option<Fact> {
        let best = self.first_best.as_ref().filter(|l| !l.pv.is_empty())?;
        let before: Vec<Line> = std::iter::once(best.clone()).chain(self.first_second.clone()).collect();
        let rest = Line { score: negate(best.score), pv: best.pv[1..].to_vec(), depth: best.depth };
        let ply = (self.start.fullmoves().get() - 1) * 2 + u32::from(self.solver == Color::Black) + 1;
        let facts = explain::explain_move(&Input {
            before: &self.start,
            ply,
            played: &best.pv[0],
            previous: None,
            class: MoveClass::Great,
            lines_before: &before,
            lines_after: std::slice::from_ref(&rest),
        });
        facts.into_iter().find(|f| match kind {
            Kind::Win => matches!(f, Fact::Mates { .. } | Fact::Promotes { .. } | Fact::WinsMaterial { .. }),
            Kind::Hold => matches!(f, Fact::Draws { .. } | Fact::OnlyMove { reason: Some(_), .. }),
        })
    }
}

/// The motifs of the solution line, the explanations' names, plus mate themes and the puzzle's length.
fn themes(start: &Chess, solution: &[String], walk: &Walk, solver: Color, score: Score, kind: Kind) -> Vec<String> {
    let mut out = Vec::new();
    // Mate themes only when the solution plays the mate out; a long mate cut off after
    // [`MAX_SOLVER_MOVES`] is a winning line like any other.
    let mut end = start.clone();
    for u in solution {
        let Some(m) = parse(&end, u) else { break };
        end.play_unchecked(m);
    }
    if let Score::Mate(n) = score
        && n > 0
        && end.is_checkmate()
    {
        out.push("mate".to_string());
        if n <= 5 {
            out.push(format!("mateIn{n}"));
        }
        if walk.end.is_checkmate() && walk.back_rank_mate() {
            out.push("backRankMate".to_string());
        }
    } else if kind == Kind::Win
        && let Some(m) = motifs::win(walk, solver, &[], None).and_then(|w| w.motif)
    {
        out.push(m.id().to_string());
    }
    let mut p = start.clone();
    for u in solution {
        let Some(m) = parse(&p, u) else { break };
        if p.turn() == solver && m.promotion().is_some() && m.role() == Role::Pawn {
            out.push("promotion".to_string());
        }
        p.play_unchecked(m);
    }
    out.push(
        match solution.len().div_ceil(2) {
            1 => "oneMove",
            2 => "short",
            3 => "long",
            _ => "veryLong",
        }
        .to_string(),
    );
    out.dedup();
    out
}

pub mod lichess;
pub mod rating;
pub mod repetition;
pub mod runs;
pub mod weak;

#[cfg(test)]
mod tests;
