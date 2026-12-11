//! Playing a drill against the tablebase: the result of a position, judging the user's move,
//! the opponent's reply, when the goal is reached, the tablebase line and the move limit.
//!
//! Results count the 50-move rule as the tables do: a win that needs more than 50 moves without
//! a capture or pawn move (a "cursed win") is a draw.

use std::path::Path;

use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, Move, Position, Role, Square};
use shakmaty_syzygy::{SyzygyError, Tablebase as Syzygy, Wdl};

/// A result from one side's view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Res {
    Loss,
    Draw,
    Win,
}

impl Res {
    fn of(w: Wdl) -> Self {
        match w {
            Wdl::Win => Res::Win,
            Wdl::Loss => Res::Loss,
            _ => Res::Draw,
        }
    }

    /// The other side's view.
    pub fn flip(self) -> Self {
        match self {
            Res::Win => Res::Loss,
            Res::Loss => Res::Win,
            Res::Draw => Res::Draw,
        }
    }
}

/// What a drill asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Goal {
    /// Give mate.
    Mate,
    /// Keep the win until a won conversion: a promotion, or the opponent's last piece taken.
    Win,
    /// Keep the draw for [`HOLD_MOVES`] moves, or until no pawn is left.
    Draw,
}

impl Goal {
    /// The result the drill starts from.
    pub fn res(self) -> Res {
        match self {
            Goal::Mate | Goal::Win => Res::Win,
            Goal::Draw => Res::Draw,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Goal::Mate => "mate",
            Goal::Win => "win",
            Goal::Draw => "draw",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Goal::Mate, Goal::Win, Goal::Draw].into_iter().find(|g| g.id() == s)
    }
}

/// Moves a draw must be held for.
pub const HOLD_MOVES: u32 = 20;

/// The move limit for mate and win goals: the optimum plus half of it, at least 5 more moves
///. A draw has no limit; it is held for [`HOLD_MOVES`].
pub fn limit(goal: Goal, optimum: u32) -> Option<u32> {
    (goal != Goal::Draw).then(|| optimum + (optimum.div_ceil(2)).max(5))
}

#[derive(Debug, thiserror::Error)]
pub enum TbError {
    /// A table the position needs is not there.
    #[error("the endgame table {0} is missing")]
    Missing(String),
    /// More pieces than any table that is there.
    #[error("no endgame tables for {0} pieces")]
    TooManyPieces(usize),
    #[error("could not read the endgame tables: {0}")]
    Probe(String),
}

impl TbError {
    /// The tables that are there do not cover the position (as against a failed read).
    pub fn not_covered(&self) -> bool {
        matches!(self, TbError::Missing(_) | TbError::TooManyPieces(_))
    }
}

impl From<SyzygyError> for TbError {
    fn from(e: SyzygyError) -> Self {
        match e {
            SyzygyError::MissingTable { material, .. } => TbError::Missing(material.to_string()),
            // The count is filled in by `Tablebase`, which has the position.
            SyzygyError::TooManyPieces => TbError::TooManyPieces(0),
            e => TbError::Probe(e.to_string()),
        }
    }
}

/// Where results come from: the local tables, or the Lichess tablebase API for your own
/// positions with 6 or 7 pieces.
pub trait Probe {
    /// The result for the side to move, with the 50-move rule (a cursed win is a draw).
    fn result(&self, pos: &Chess) -> Result<Res, TbError>;
    /// Plies to the next capture or pawn move (or mate) on the best line, from the side to move:
    /// positive when it wins, negative when it loses, 0 for a draw.
    fn dtz(&self, pos: &Chess) -> Result<i32, TbError>;
    /// The tables' move for the side to move.
    fn best(&self, pos: &Chess) -> Result<Option<Move>, TbError>;
    /// Each position asked costs a request: the opponent then plays the tables' own move instead
    /// of weighing every reply.
    fn costly(&self, _pos: &Chess) -> bool {
        false
    }
}

impl Probe for Tablebase {
    fn result(&self, pos: &Chess) -> Result<Res, TbError> {
        Tablebase::result(self, pos)
    }
    fn dtz(&self, pos: &Chess) -> Result<i32, TbError> {
        Tablebase::dtz(self, pos)
    }
    fn best(&self, pos: &Chess) -> Result<Option<Move>, TbError> {
        Tablebase::best(self, pos)
    }
}

/// The tables of one or more directories.
pub struct Tablebase {
    tb: Syzygy<Chess>,
    files: usize,
}

impl Tablebase {
    /// Adds the tables of each directory that exists; others are skipped.
    pub fn open<P: AsRef<Path>>(dirs: impl IntoIterator<Item = P>) -> Self {
        let mut tb = Syzygy::new();
        let mut files = 0;
        for dir in dirs {
            if let Ok(n) = tb.add_directory(dir) {
                files += n;
            }
        }
        Self { tb, files }
    }

    /// Table files found.
    pub fn files(&self) -> usize {
        self.files
    }

    /// The result for the side to move.
    pub fn result(&self, pos: &Chess) -> Result<Res, TbError> {
        if pos.is_checkmate() {
            return Ok(Res::Loss);
        }
        if pos.is_stalemate() || pos.is_insufficient_material() {
            return Ok(Res::Draw);
        }
        let pieces = pos.board().occupied().count();
        Ok(Res::of(self.tb.probe_wdl(pos).map_err(|e| pieces_in(e, pieces))?.after_zeroing()))
    }

    /// Plies to the next capture or pawn move (or mate) on the best line, from the side to move:
    /// positive when it wins, negative when it loses, 0 for a draw.
    pub fn dtz(&self, pos: &Chess) -> Result<i32, TbError> {
        if pos.is_checkmate() {
            return Ok(0);
        }
        let pieces = pos.board().occupied().count();
        Ok(self.tb.probe_dtz(pos).map_err(|e| pieces_in(e, pieces))?.ignore_rounding().0)
    }

    /// The tablebase's move for the side to move.
    pub fn best(&self, pos: &Chess) -> Result<Option<Move>, TbError> {
        if pos.is_game_over() {
            return Ok(None);
        }
        let pieces = pos.board().occupied().count();
        Ok(self.tb.best_move(pos).map_err(|e| pieces_in(e, pieces))?.map(|(m, _)| m))
    }
}

fn pieces_in(e: SyzygyError, pieces: usize) -> TbError {
    match TbError::from(e) {
        TbError::TooManyPieces(_) => TbError::TooManyPieces(pieces),
        e => e,
    }
}

pub(crate) fn after(pos: &Chess, m: &Move) -> Chess {
    let mut p = pos.clone();
    p.play_unchecked(*m);
    p
}

/// The user's move from one square to another. A promotion is to a queen unless another piece
/// keeps a better result (a rook to avoid stalemate, for example).
pub fn resolve(tb: &dyn Probe, pos: &Chess, from: Square, to: Square, promotion: Option<Role>) -> Result<Option<Move>, TbError> {
    let moves: Vec<Move> = pos.legal_moves().into_iter().filter(|m| m.from() == Some(from) && m.to() == to).collect();
    if moves.len() <= 1 || promotion.is_some() {
        return Ok(moves.into_iter().find(|m| promotion.is_none() || m.promotion() == promotion));
    }
    let mut best: Option<(Res, bool, Move)> = None;
    for m in moves {
        let res = tb.result(&after(pos, &m))?.flip();
        let queen = m.promotion() == Some(Role::Queen);
        if best.is_none_or(|(r, q, _)| (res, queen) > (r, q)) {
            best = Some((res, queen, m));
        }
    }
    Ok(best.map(|(_, _, m)| m))
}

/// How the user's move went: the result from the user's side before and after it, and when it
/// changed the result a move that keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    pub before: Res,
    pub after: Res,
    pub better: Option<Move>,
}

impl Judged {
    /// The move threw away a win or lost a draw.
    pub fn mistake(&self) -> bool {
        self.after < self.before
    }
}

pub fn judge(tb: &dyn Probe, pos: &Chess, m: &Move) -> Result<Judged, TbError> {
    let before = tb.result(pos)?;
    let after = tb.result(&after(pos, m))?.flip();
    let better = if after < before { tb.best(pos)? } else { None };
    Ok(Judged { before, after, better })
}

/// A small seeded random number for picking among equal moves (splitmix64).
pub(crate) fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The opponent's reply, perfect play from the tables: its best result first; when it loses,
/// the longest defence; when it cannot win, the drawing move that leaves the user the most
/// losing replies. Equal moves are picked with `seed`, so a drill does not always go the same way.
pub fn reply(tb: &dyn Probe, pos: &Chess, seed: u64) -> Result<Option<Move>, TbError> {
    let moves = pos.legal_moves();
    if moves.is_empty() {
        return Ok(None);
    }
    // From the API, weighing every reply would cost a request each: its own move is the longest
    // defence or the best try already.
    if tb.costly(pos) {
        return tb.best(pos);
    }
    let mut scored: Vec<(Res, i64, Move)> = Vec::with_capacity(moves.len());
    for m in &moves {
        let next = after(pos, m);
        let res = tb.result(&next)?.flip();
        scored.push((res, 0, *m));
    }
    let top = scored.iter().map(|s| s.0).max().expect("moves");
    scored.retain(|s| s.0 == top);
    match top {
        // Ahead after a mistake the user took back: the tables' own move.
        Res::Win => return tb.best(pos),
        // The longest defence: the user's distance to the next zeroing move (or mate), largest.
        Res::Loss => {
            for s in &mut scored {
                s.1 = i64::from(tb.dtz(&after(pos, &s.2))?.abs());
            }
        }
        // The most testing drawing move: the user's replies that lose.
        Res::Draw => {
            for s in &mut scored {
                let next = after(pos, &s.2);
                let mut traps = 0;
                for r in next.legal_moves() {
                    if tb.result(&after(&next, &r))? == Res::Win {
                        traps += 1;
                    }
                }
                s.1 = traps;
            }
        }
    }
    let high = scored.iter().map(|s| s.1).max().expect("moves");
    let equal: Vec<Move> = scored.into_iter().filter(|s| s.1 == high).map(|s| s.2).collect();
    Ok(Some(equal[(mix(seed) % equal.len() as u64) as usize]))
}

/// How a drill's goal was reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reached {
    /// The user gave mate.
    Mate,
    /// The user promoted and keeps the win.
    Promoted,
    /// The user took the opponent's last piece and keeps the win.
    Captured,
    /// The last pawn fell or promoted (or too little material is left, or stalemate) and the
    /// draw is safe.
    DeadDraw,
    /// The draw was held for [`HOLD_MOVES`] moves.
    Held,
}

/// Whether the goal is reached after `last` led to `pos`. `user` is the user's color,
/// `user_moves` the moves the user has made.
pub fn reached(tb: &dyn Probe, pos: &Chess, last: &Move, goal: Goal, user: Color, user_moves: u32) -> Result<Option<Reached>, TbError> {
    let by_user = pos.turn() != user;
    if pos.is_checkmate() {
        return Ok(by_user.then_some(Reached::Mate));
    }
    let res = if pos.turn() == user { tb.result(pos)? } else { tb.result(pos)?.flip() };
    Ok(match goal {
        Goal::Mate => None,
        Goal::Win => {
            let bare = (pos.board().by_color(!user) & !pos.board().kings()).is_empty();
            (by_user && res == Res::Win)
                .then(|| if last.is_promotion() { Some(Reached::Promoted) } else if last.is_capture() && bare { Some(Reached::Captured) } else { None })
                .flatten()
        }
        Goal::Draw if res < Res::Draw => None,
        Goal::Draw => {
            // The last pawn just fell or promoted (a drawn position without pawns from the
            // start, your own, must still be held), or too little is left to win.
            let gone = pos.board().pawns().is_empty() && (last.is_capture() || last.is_promotion());
            let dead = gone || pos.is_insufficient_material() || pos.is_stalemate();
            if dead {
                Some(Reached::DeadDraw)
            } else if by_user && user_moves >= HOLD_MOVES {
                Some(Reached::Held)
            } else {
                None
            }
        }
    })
}

/// The tablebase line from `start` until the goal (the tables' moves for the user, the longest
/// defence or most testing move for the opponent, the first of equal ones), at most
/// `max_user_moves` user moves.
pub fn line(tb: &dyn Probe, start: &Chess, goal: Goal, user: Color, max_user_moves: u32) -> Result<Vec<Move>, TbError> {
    let mut pos = start.clone();
    let mut moves = Vec::new();
    let mut user_moves = 0;
    while user_moves < max_user_moves {
        let m = if pos.turn() == user { tb.best(&pos)? } else { reply(tb, &pos, 0)? };
        let Some(m) = m else { break };
        if pos.turn() == user {
            user_moves += 1;
        }
        pos.play_unchecked(m);
        moves.push(m);
        if reached(tb, &pos, &m, goal, user, user_moves)?.is_some() {
            break;
        }
    }
    Ok(moves)
}

/// The user's moves on the tablebase line to a mate or win goal: the optimum the move limit is
/// measured against. `None` for a draw goal, or when the line does not reach the goal.
pub fn optimum(tb: &dyn Probe, start: &Chess, goal: Goal) -> Result<Option<u32>, TbError> {
    if goal == Goal::Draw {
        return Ok(None);
    }
    let user = start.turn();
    let moves = line(tb, start, goal, user, 120)?;
    let mut pos = start.clone();
    let mut user_moves = 0;
    for m in &moves {
        if pos.turn() == user {
            user_moves += 1;
        }
        pos.play_unchecked(*m);
        if reached(tb, &pos, m, goal, user, user_moves)?.is_some() {
            return Ok(Some(user_moves));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_the_optimum_and_half_at_least_five_more() {
        assert_eq!(limit(Goal::Mate, 10), Some(15));
        assert_eq!(limit(Goal::Win, 4), Some(9));
        assert_eq!(limit(Goal::Mate, 33), Some(50));
        assert_eq!(limit(Goal::Draw, 0), None);
    }

    #[test]
    fn results_flip_and_order() {
        assert!(Res::Loss < Res::Draw && Res::Draw < Res::Win);
        assert_eq!(Res::Win.flip(), Res::Loss);
        assert_eq!(Goal::parse("draw"), Some(Goal::Draw));
        assert_eq!(Goal::Mate.res(), Res::Win);
    }
}
