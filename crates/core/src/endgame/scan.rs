//! Your own endgame positions: the moves you played that changed the tables'
//! result (a win thrown away, a draw lost). Each becomes a drill from the position before the
//! move, with the result you had there as the goal.
//!
//! Only positions with up to 7 pieces are asked; which of them the tables cover depends on what
//! is there (the pack, all tables up to 5 pieces, your folder, the API for 6 and 7).

use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position, fen::Fen, uci::UciMove};

use super::play::{Goal, Probe, Res, TbError, after};

/// Positions with more pieces are not asked (no tables, nor the API).
pub const MAX_PIECES: usize = 7;

/// A move of yours that changed the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The move's half-move in the game, counting it (1 = the first move).
    pub ply: u32,
    /// The position before it.
    pub fen: String,
    pub goal: Goal,
    /// Your move (UCI).
    pub played: String,
}

/// Your moves in positions with up to 7 pieces that no table covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Uncovered {
    /// Up to 5 pieces: all tables up to 5 pieces would cover them.
    pub small: u32,
    /// 6 or 7 pieces: a 6 or 7 piece set, or the Lichess API.
    pub large: u32,
}

impl Uncovered {
    pub fn add(&mut self, o: Uncovered) {
        self.small += o.small;
        self.large += o.large;
    }
}

/// The goal for a position the user wins or draws.
pub fn goal_for(pos: &Chess, res: Res) -> Option<Goal> {
    let user = pos.turn();
    match res {
        Res::Win if (pos.board().by_color(!user) & !pos.board().kings()).is_empty() => Some(Goal::Mate),
        Res::Win => Some(Goal::Win),
        Res::Draw => Some(Goal::Draw),
        Res::Loss => None,
    }
}

/// Scans one game: `start` (the game's first position), its moves in UCI, and your color.
/// A failed read (not a missing table) stops the scan, so it can be done again later.
pub fn scan_game(tb: &dyn Probe, start: Chess, moves: &[String], user: Color, mode: CastlingMode) -> Result<(Vec<Found>, Uncovered), TbError> {
    let mut pos = start;
    let mut found = Vec::new();
    let mut uncovered = Uncovered::default();
    for (i, uci) in moves.iter().enumerate() {
        let Some(m) = UciMove::from_ascii(uci.as_bytes()).ok().and_then(|u| u.to_move(&pos).ok()) else { break };
        let pieces = pos.board().occupied().count();
        if pos.turn() == user && pieces <= MAX_PIECES && pos.castles().castling_rights().is_empty() {
            let next = after(&pos, &m);
            match judge(tb, &pos, &next) {
                Ok(Some((before, goal))) if goal_for(&pos, before) == Some(goal) => found.push(Found {
                    ply: i as u32 + 1,
                    fen: Fen::from_position(&pos, EnPassantMode::Legal).to_string(),
                    goal,
                    played: UciMove::from_move(m, mode).to_string(),
                }),
                Ok(_) => {}
                Err(e) if e.not_covered() => {
                    if pieces <= 5 {
                        uncovered.small += 1;
                    } else {
                        uncovered.large += 1;
                    }
                }
                Err(e) => return Err(e),
            }
        }
        pos.play_unchecked(m);
    }
    Ok((found, uncovered))
}

/// The result before the move and the goal it set, when the move made it worse.
fn judge(tb: &dyn Probe, pos: &Chess, next: &Chess) -> Result<Option<(Res, Goal)>, TbError> {
    let before = tb.result(pos)?;
    if before == Res::Loss {
        return Ok(None);
    }
    let after = tb.result(next)?.flip();
    Ok((after < before).then(|| goal_for(pos, before).map(|g| (before, g))).flatten())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use shakmaty::Move;

    use super::*;

    /// Results by FEN board; anything else is not covered.
    struct Table(HashMap<&'static str, Res>);

    impl Probe for Table {
        fn result(&self, pos: &Chess) -> Result<Res, TbError> {
            let board = Fen::from_position(pos, EnPassantMode::Legal).to_string();
            let board = board.split(' ').next().unwrap().to_string();
            let res = self.0.get(board.as_str()).copied().ok_or(TbError::Missing(board))?;
            Ok(res)
        }
        fn dtz(&self, _: &Chess) -> Result<i32, TbError> {
            unreachable!()
        }
        fn best(&self, _: &Chess) -> Result<Option<Move>, TbError> {
            unreachable!()
        }
    }

    fn pos(fen: &str) -> Chess {
        fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap()
    }

    #[test]
    fn finds_the_move_that_threw_the_win_away_and_counts_what_no_table_covers() {
        // K+R v K+P, White (you) to move and winning; Kb7 lets the pawn run (a draw), the
        // opponent's move is not judged, and a later position has no table.
        let t = Table(HashMap::from([
            ("K7/2R5/6k1/7p/8/8/8/8", Res::Win),
            ("8/1KR5/6k1/7p/8/8/8/8", Res::Draw),
        ]));
        let moves: Vec<String> = ["a8b7", "h5h4", "c7c1"].map(String::from).to_vec();
        let (found, uncovered) = scan_game(&t, pos("K7/2R5/6k1/7p/8/8/8/8 w - - 0 1"), &moves, Color::White, CastlingMode::Standard).unwrap();
        assert_eq!(found, vec![Found { ply: 1, fen: "K7/2R5/6k1/7p/8/8/8/8 w - - 0 1".into(), goal: Goal::Win, played: "a8b7".into() }]);
        assert_eq!(uncovered, Uncovered { small: 1, large: 0 }, "the position before c7c1");
    }

    #[test]
    fn a_win_against_a_bare_king_is_a_mate_goal_and_a_lost_position_is_never_a_mistake() {
        assert_eq!(goal_for(&pos("8/8/8/4k3/8/8/8/3QK3 w - - 0 1"), Res::Win), Some(Goal::Mate));
        assert_eq!(goal_for(&pos("8/8/8/4k3/8/8/8/3QK3 b - - 0 1"), Res::Loss), None);
        assert_eq!(goal_for(&pos("8/8/8/4k3/8/8/8/3QK3 b - - 0 1"), Res::Draw), Some(Goal::Draw));
    }

    #[test]
    fn the_opponents_moves_and_big_positions_are_not_asked() {
        let t = Table(HashMap::new());
        let start = pos("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let (found, uncovered) = scan_game(&t, start, &["e2e4".to_string(), "e7e5".to_string()], Color::Black, CastlingMode::Standard).unwrap();
        assert!(found.is_empty());
        assert_eq!(uncovered, Uncovered::default());
    }
}
