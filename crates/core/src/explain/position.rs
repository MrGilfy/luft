//! Positional hints: what the structure at the end of the line played looks like compared
//! with the end of the best line. They describe the position, not why the engine prefers the
//! other line, so the UI marks them as less certain; they are only given where no tactic
//! explains the move. Files are named instead of squares: the pawns may only get there along
//! the line.

use serde::Serialize;
use shakmaty::{Bitboard, Board, Chess, Color, File, Position, Rank, Square};

/// One structural difference, from the point of view of the side that moved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Hint {
    /// The mover has two or more pawns on this file (`a` … `h`); `isolated`: and none on the
    /// files next to it.
    DoubledPawns { file: char, isolated: bool },
    /// The mover has a pawn on this file and none on the files next to it.
    IsolatedPawn { file: char },
    /// The mover's only bishop is hemmed in by its own pawns, blocked on its colour.
    BadBishop { light: bool },
    /// Fewer of the mover's pawns in front of its castled king, with the opponent's queen on the
    /// board.
    KingCover,
    /// The opponent has a passed pawn on this file.
    PassedPawn { file: char },
    /// The opponent has the bishop pair, and the mover does not.
    BishopPair,
    /// A file without pawns on which the opponent has a rook or queen and the mover has none.
    OpenFile { file: char },
}

/// At most this many hints for a move.
const MAX_HINTS: usize = 3;

/// The hints for the mover: what is true at the end of the line played and not at the end of
/// the best line.
pub(super) fn hints(played: &Chess, best: &Chess, mover: Color) -> Vec<Hint> {
    let (p, b) = (played.board(), best.board());
    let mut out = Vec::new();
    for file in File::ALL {
        if pawns_on(p, mover, file) >= 2 && pawns_on(b, mover, file) < 2 {
            out.push(Hint::DoubledPawns { file: file.char(), isolated: isolated(p, mover, file) });
        }
    }
    for file in File::ALL {
        let doubled = out.iter().any(|h| matches!(h, Hint::DoubledPawns { file: f, .. } if *f == file.char()));
        if isolated(p, mover, file) && !isolated(b, mover, file) && !doubled {
            out.push(Hint::IsolatedPawn { file: file.char() });
        }
    }
    if let Some(light) = bad_bishop(p, mover)
        && bad_bishop(b, mover).is_none()
    {
        out.push(Hint::BadBishop { light });
    }
    if king_cover(p, mover).zip(king_cover(b, mover)).is_some_and(|(x, y)| x < y) && !(p.queens() & p.by_color(!mover)).is_empty() {
        out.push(Hint::KingCover);
    }
    for file in File::ALL {
        if passed_on(p, !mover, file) && !passed_on(b, !mover, file) {
            out.push(Hint::PassedPawn { file: file.char() });
        }
    }
    if bishop_pair(p, !mover) && !bishop_pair(p, mover) && !(bishop_pair(b, !mover) && !bishop_pair(b, mover)) {
        out.push(Hint::BishopPair);
    }
    for file in File::ALL {
        if holds_open_file(p, !mover, file) && !holds_open_file(b, !mover, file) {
            out.push(Hint::OpenFile { file: file.char() });
        }
    }
    out.truncate(MAX_HINTS);
    out
}

fn pawns(board: &Board, color: Color) -> Bitboard {
    board.pawns() & board.by_color(color)
}

fn pawns_on(board: &Board, color: Color, file: File) -> usize {
    (pawns(board, color) & Bitboard::from_file(file)).count()
}

fn neighbours(file: File) -> Bitboard {
    [file.offset(-1), file.offset(1)].into_iter().flatten().map(Bitboard::from_file).fold(Bitboard::EMPTY, |a, b| a | b)
}

fn isolated(board: &Board, color: Color, file: File) -> bool {
    pawns_on(board, color, file) > 0 && (pawns(board, color) & neighbours(file)).is_empty()
}

/// A pawn of `color` on `file` with no opposing pawn ahead of it on its file or the files next
/// to it.
fn passed_on(board: &Board, color: Color, file: File) -> bool {
    let theirs = pawns(board, !color) & (Bitboard::from_file(file) | neighbours(file));
    (pawns(board, color) & Bitboard::from_file(file)).into_iter().any(|sq| {
        theirs.into_iter().all(|t| match color {
            Color::White => t.rank() <= sq.rank(),
            Color::Black => t.rank() >= sq.rank(),
        })
    })
}

/// The file has no pawns, `color` has a rook or queen on it, and the other side has none.
fn holds_open_file(board: &Board, color: Color, file: File) -> bool {
    let f = Bitboard::from_file(file);
    let heavy = board.rooks() | board.queens();
    (board.pawns() & f).is_empty() && (heavy & f & board.by_color(color)).any() && (heavy & f & board.by_color(!color)).is_empty()
}

fn bishop_pair(board: &Board, color: Color) -> bool {
    let bishops = board.bishops() & board.by_color(color);
    !(bishops & Bitboard::LIGHT_SQUARES).is_empty() && !(bishops & Bitboard::DARK_SQUARES).is_empty()
}

/// The mover's only bishop, if it is bad: at least three of its own pawns on its colour, two
/// of them blocked by an opposing pawn. `light`: a light-squared bishop.
fn bad_bishop(board: &Board, color: Color) -> Option<bool> {
    let bishops = board.bishops() & board.by_color(color);
    if bishops.count() != 1 {
        return None;
    }
    let light = bishops.intersects(Bitboard::LIGHT_SQUARES);
    let colour = if light { Bitboard::LIGHT_SQUARES } else { Bitboard::DARK_SQUARES };
    let own = pawns(board, color) & colour;
    let blocked = own.into_iter().filter(|sq| sq.offset(if color == Color::White { 8 } else { -8 }).is_some_and(|f| pawns(board, !color).contains(f))).count();
    (own.count() >= 3 && blocked >= 2).then_some(light)
}

/// Pawns in front of a castled king (on the files next to it and its own, up to two ranks
/// ahead); `None` when the king is not on a wing of its back two ranks.
fn king_cover(board: &Board, color: Color) -> Option<usize> {
    let king: Square = board.king_of(color)?;
    let home = [color.relative_rank(Rank::First), color.relative_rank(Rank::Second)];
    if !home.contains(&king.rank()) || matches!(king.file(), File::D | File::E) {
        return None;
    }
    let files = Bitboard::from_file(king.file()) | neighbours(king.file());
    let ahead = (1..=2).filter_map(|d| king.rank().offset(if color == Color::White { d } else { -d })).map(Bitboard::from_rank).fold(Bitboard::EMPTY, |a, b| a | b);
    Some((pawns(board, color) & files & ahead).count())
}

#[cfg(test)]
mod tests {
    use shakmaty::{CastlingMode, fen::Fen};

    use super::*;

    fn pos(fen: &str) -> Chess {
        fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap()
    }

    fn end(fen: &str, pv: &[&str]) -> Chess {
        let pv: Vec<String> = pv.iter().map(|s| s.to_string()).collect();
        let walk = crate::explain::Walk::new(&pos(fen), &pv, 1);
        assert_eq!(walk.moves.len(), pv.len());
        walk.end
    }

    #[test]
    fn structure_after_the_line_against_the_best_line() {
        // A game (9. Ng5): the line played against the best line (9. Nbd2).
        let played = end(
            "r1bq1rk1/ppp2ppp/1b1p1n2/nP2p1N1/2B1P3/2PP4/P4PPP/RNBQ1RK1 b - - 2 9",
            &["a5c4", "d3c4", "h7h6", "g5f3", "f6e4", "a2a4", "a7a6", "c1e3", "b6e3", "f2e3"],
        );
        let best = end(
            "r1bq1rk1/ppp2ppp/1b1p1n2/nP2p3/2B1P3/2PP1N2/P4PPP/RNBQ1RK1 w - - 1 9",
            &["b1d2", "d6d5", "e4d5", "f6d5", "d2e4", "a5c4", "d3c4", "d5f6", "d1e2", "f6e4"],
        );
        let h = hints(&played, &best, Color::White);
        // The c-pawns are doubled after both lines: not news.
        assert!(!h.iter().any(|x| matches!(x, Hint::DoubledPawns { file: 'c', .. })), "{h:?}");
        assert!(h.contains(&Hint::IsolatedPawn { file: 'e' }), "{h:?}");
    }

    #[test]
    fn the_rules_one_by_one() {
        let b = pos("2b2bk1/5ppp/8/8/3p4/8/5PPP/6K1 w - - 0 1");
        assert!(passed_on(b.board(), Color::Black, File::D));
        assert!(bishop_pair(b.board(), Color::Black) && !bishop_pair(b.board(), Color::White));
        assert_eq!(king_cover(b.board(), Color::White), Some(3));
        let doubled = pos("6k1/8/8/8/8/2P5/2P5/6K1 w - - 0 1");
        assert_eq!(pawns_on(doubled.board(), Color::White, File::C), 2);
        assert!(isolated(doubled.board(), Color::White, File::C));
        // A light-squared bishop behind pawns on c4, d5 and e4, all light and all blocked.
        let bad = pos("6k1/8/3p4/2pPp3/2P1P3/8/8/5BK1 w - - 0 1");
        assert_eq!(bad_bishop(bad.board(), Color::White), Some(true));
        // The d-file is open; Black's rook is on it, White's rook is not.
        let open = pos("3r2k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1");
        assert!(holds_open_file(open.board(), Color::Black, File::D));
        let contested = pos("3r2k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1");
        assert!(!holds_open_file(contested.board(), Color::Black, File::D));
        let closed = pos("3r2k1/3p1ppp/8/8/8/8/5PPP/6K1 w - - 0 1");
        assert!(!holds_open_file(closed.board(), Color::Black, File::D));
        assert_eq!(hints(&open, &contested, Color::White), [Hint::OpenFile { file: 'd' }]);
    }
}
