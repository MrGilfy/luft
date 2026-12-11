//! Game phases, after the rules of Lichess's divider (scalachess `Divider`, ideas only):
//! the middlegame starts at the first position with at most 10 majors and minors, or a sparse
//! back rank (fewer than 4 own pieces on the first rank), or a "mixedness" above 150; the
//! endgame at the first position with at most 6 majors and minors.

use shakmaty::{Bitboard, Board, Color};

/// Pieces other than kings and pawns.
fn majors_and_minors(board: &Board) -> u32 {
    (board.occupied() & !(board.kings() | board.pawns())).count() as u32
}

fn backrank_sparse(board: &Board) -> bool {
    (Bitboard::from_rank(shakmaty::Rank::First) & board.white()).count() < 4
        || (Bitboard::from_rank(shakmaty::Rank::Eighth) & board.black()).count() < 4
}

fn score(y: i32, white: u32, black: u32) -> i32 {
    match (white, black) {
        (0, 1) => 1 + y,
        (0, 2) if y < 6 => 2 + (6 - y),
        (0, 3) | (0, 4) if y < 7 => 3 + (7 - y),
        (1, 0) => 1 + (8 - y),
        (1, 1) => 5 + (4 - y).abs(),
        (1, 2) => 4 + (7 - y),
        (1, 3) => 5 + (7 - y),
        (2, 0) if y > 2 => 2 + (y - 2),
        (2, 1) => 4 + (y - 1),
        (2, 2) => 7,
        (3, 0) if y > 1 => 3 + (y - 1),
        (3, 1) => 5 + (y - 1),
        (4, 0) if y > 1 => 3 + (y - 1),
        _ => 0,
    }
}

/// How much the two sides' pieces are mixed: 2×2 regions scored by who stands in them.
fn mixedness(board: &Board) -> i32 {
    let mut total = 0;
    for y in 0..7 {
        for x in 0..7 {
            let region = Bitboard(0x0303u64 << (x + 8 * y));
            let white = (region & board.by_color(Color::White)).count() as u32;
            let black = (region & board.by_color(Color::Black)).count() as u32;
            total += score(y + 1, white, black);
        }
    }
    total
}

/// Plies (index into the positions, 0 = start) where middlegame and endgame begin.
pub fn divide(boards: &[Board]) -> (Option<usize>, Option<usize>) {
    let middle = boards
        .iter()
        .position(|b| majors_and_minors(b) <= 10 || backrank_sparse(b) || mixedness(b) > 150);
    let end = middle.and_then(|_| boards.iter().position(|b| majors_and_minors(b) <= 6));
    let middle = match (middle, end) {
        (Some(m), Some(e)) if m >= e => None,
        _ => middle,
    };
    (middle, end)
}

#[cfg(test)]
mod tests {
    use shakmaty::{CastlingMode, Chess, Position, fen::Fen};

    use super::*;

    fn board(fen: &str) -> Board {
        let pos: Chess = fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap();
        pos.board().clone()
    }

    #[test]
    fn start_is_opening_and_few_pieces_are_an_endgame() {
        let start = Board::default();
        // Eight majors and minors left: middlegame, not yet an endgame.
        let middle = board("r2q1rk1/pp3ppp/2n5/3p4/3P4/2N5/PP3PPP/R2Q1RK1 w - - 0 15");
        let end = board("8/5pk1/6p1/8/3R4/6P1/r4PK1/8 w - - 0 40");
        let (m, e) = divide(&[start.clone(), start.clone(), middle.clone(), middle, end]);
        assert_eq!(m, Some(2));
        assert_eq!(e, Some(4));
        assert_eq!(divide(&[start.clone(), start]), (None, None));
    }
}
