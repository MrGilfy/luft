//! The built-in drills. Positions are chess knowledge; their names and texts are our own
//! and live in the app's message catalog under the drill's id. Every position is checked against
//! the tables in the tests: the side to move is the user, and the tables' result is the goal's.
//! Most were found by searching the tables for positions where one move keeps the result, then
//! picked by hand (checkpoint 2); the basic mates also come as random positions.

use serde::Serialize;
use shakmaty::{Board, CastlingMode, Chess, Color, FromSetup, Piece, Position, Role, Setup, Square, fen::Fen};

use super::play::{self, Goal, Res, Tablebase, TbError, mix};

/// The topics, in the order the screen shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    /// Mating a bare king.
    Mates,
    /// King and pawn endgames.
    Pawns,
    /// Rook endgames, rook against pawn among them.
    Rooks,
    /// Queen against pawn and against rook.
    Queens,
    /// Your own positions from your games (checkpoint 3); no built-in drill has it.
    Yours,
}

pub const TOPICS: [Topic; 5] = [Topic::Mates, Topic::Pawns, Topic::Rooks, Topic::Queens, Topic::Yours];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drill {
    /// Stable: progress is stored under it.
    pub id: &'static str,
    pub topic: Topic,
    /// The user is the side to move. For a random drill, a position of its material.
    pub fen: &'static str,
    pub goal: Goal,
    /// A random drill (basic mates): a new position on every start, at least this many of
    /// your moves from mate.
    pub random: Option<u32>,
}

impl Drill {
    pub fn position(&self) -> Result<Chess, String> {
        let fen: Fen = self.fen.parse().map_err(|e| format!("{e}"))?;
        fen.into_position(CastlingMode::Standard).map_err(|e| format!("{e}"))
    }

    /// The side the user plays.
    pub fn user(&self) -> Color {
        self.position().map(|p| p.turn()).unwrap_or(Color::White)
    }
}

const fn drill(id: &'static str, topic: Topic, fen: &'static str, goal: Goal) -> Drill {
    Drill { id, topic, fen, goal, random: None }
}

const fn random(id: &'static str, fen: &'static str, min: u32) -> Drill {
    Drill { id, topic: Topic::Mates, fen, goal: Goal::Mate, random: Some(min) }
}

use Goal::{Draw, Mate, Win};
use Topic::{Mates, Pawns, Queens, Rooks};

pub static DRILLS: &[Drill] = &[
    // Basic mates: drive the king to the edge (with bishop and knight, to a corner of the
    // bishop's color) and mate it without stalemate.
    drill("mate-q-1", Mates, "8/8/8/4k3/8/8/8/3QK3 w - - 0 1", Mate),
    drill("mate-q-2", Mates, "8/8/2k5/8/8/5K2/8/7Q w - - 0 1", Mate),
    drill("mate-r-1", Mates, "8/8/8/4k3/8/8/8/R3K3 w - - 0 1", Mate),
    drill("mate-r-2", Mates, "8/8/8/8/3k4/8/8/4K2R w - - 0 1", Mate),
    drill("mate-bb-1", Mates, "8/8/8/4k3/8/8/8/2B1KB2 w - - 0 1", Mate),
    drill("mate-bn-1", Mates, "k7/8/8/8/8/8/8/4KBN1 w - - 0 1", Mate),
    drill("mate-bn-2", Mates, "7k/8/8/8/8/8/8/4KBN1 w - - 0 1", Mate),
    // King and pawn against king, each checked with the tables (2026-12-03): one move keeps the
    // result in all but one, and it is a king move. Winning: the king goes in front of the pawn
    // (the pawn's own move throws the win away); a spare pawn move gains the opposition.
    drill("pawn-win-1", Pawns, "8/8/8/4k3/8/8/3PK3/8 w - - 0 1", Win),
    drill("pawn-win-2", Pawns, "8/8/8/2k5/8/1K6/2P5/8 w - - 0 1", Win),
    drill("pawn-win-3", Pawns, "8/8/3k4/8/3K4/8/3P4/8 w - - 0 1", Win),
    // Holding: take the opposition (close, then distant), and step into the pawn's square.
    drill("pawn-draw-1", Pawns, "4k3/8/8/4K3/4P3/8/8/8 b - - 0 1", Draw),
    drill("pawn-draw-2", Pawns, "8/8/3k4/8/8/3K4/3P4/8 b - - 0 1", Draw),
    drill("pawn-square-1", Pawns, "8/K7/5k2/8/8/8/2P5/8 b - - 0 1", Draw),
    drill("pawn-square-2", Pawns, "K7/8/8/5P2/1k6/8/8/8 b - - 0 1", Draw),
    // Random positions of the basic mates, never a short one: the minimum is
    // about two thirds of the longest mate (queen 10, rook 16, two bishops 19, B+N 33).
    random("mate-q-random", "8/8/8/4k3/8/8/8/3QK3 w - - 0 1", 7),
    random("mate-r-random", "8/8/8/4k3/8/8/8/R3K3 w - - 0 1", 11),
    random("mate-bb-random", "8/8/8/4k3/8/8/8/2B1KB2 w - - 0 1", 13),
    random("mate-bn-random", "7k/8/8/8/8/8/8/4KBN1 w - - 0 1", 22),
    // King and pawn against king and pawn, each with one move that keeps the result (tables,
    // 2026-12-03): the double step wins the race (h4); the king walks beside its pawn (Kf6);
    // the king catches the other pawn first (Kd5); both run, and the double step draws (d4).
    drill("pp-race", Pawns, "8/8/p7/8/1k2K3/8/7P/8 w - - 0 1", Win),
    drill("pp-escort", Pawns, "8/1p6/3kP3/6K1/8/8/8/8 w - - 0 1", Win),
    drill("pp-catch", Pawns, "8/8/4K3/p7/4P3/8/7k/8 w - - 0 1", Win),
    drill("pp-race-draw", Pawns, "4K2k/8/8/7p/8/8/3P4/8 w - - 0 1", Draw),
    // Rook against pawn first: a common endgame at club level, the rook against a pawn its king
    // supports. One move keeps the result in each (tables, 2026-12-03).
    // The rook side wins: cut the king off along a rank (Rc5, Rh5), bring the king back the
    // shortest way (Kf5, Kd6), step back behind the pawn (Rh1), check first (Re6+).
    drill("rp-cut-1", Rooks, "K7/2R5/6k1/7p/8/8/8/8 w - - 0 1", Win),
    drill("rp-cut-2", Rooks, "6K1/8/3k4/2p5/8/8/7R/8 w - - 0 1", Win),
    drill("rp-king-1", Rooks, "8/8/5RK1/2k5/2p5/8/8/8 w - - 0 1", Win),
    drill("rp-king-2", Rooks, "8/2K5/8/7p/7k/4R3/8/8 w - - 0 1", Win),
    drill("rp-behind", Rooks, "8/8/8/8/6kp/7R/3K4/8 w - - 0 1", Win),
    drill("rp-check", Rooks, "8/8/7R/8/5p2/4k3/K7/8 w - - 0 1", Win),
    // The rook side can only draw: behind the pawn (Rd8), along the first rank (Rb1).
    drill("rp-hold-1", Rooks, "2R1K3/8/8/8/8/8/3p4/4k3 w - - 0 1", Draw),
    drill("rp-hold-2", Rooks, "8/8/8/8/1R6/3k4/3p4/7K w - - 0 1", Draw),
    // The pawn side holds: push while the king shelters it (d6, b7), the king beside it (Kb5).
    drill("rp-pawn-1", Rooks, "8/8/2K5/3P3k/8/8/8/7r w - - 0 1", Draw),
    drill("rp-pawn-2", Rooks, "8/4kr2/1P6/2K5/8/8/8/8 w - - 0 1", Draw),
    drill("rp-pawn-3", Rooks, "5k2/8/4r3/P7/K7/8/8/8 w - - 0 1", Draw),
    // Lucena (win: the king steps out, a bridge on the fourth rank) and Philidor (draw: the
    // rook on the third rank, checks from behind once the pawn has advanced).
    drill("lucena-1", Rooks, "3K4/3P1k2/8/8/8/8/r7/4R3 w - - 0 1", Win),
    drill("lucena-2", Rooks, "1K6/1P1k4/8/8/8/8/r7/2R5 w - - 0 1", Win),
    drill("philidor-1", Rooks, "4k3/R7/1r6/3KP3/8/8/8/8 b - - 0 1", Draw),
    drill("philidor-2", Rooks, "4k3/R7/4P3/3K4/8/8/8/1r6 b - - 0 1", Draw),
    // Saavedra, after 1.c7 Rd6+ 2.Kb5 Rd5+ 3.Kb4 Rd4+ 4.Kb3 Rd3+ 5.Kc2 Rd4:
    // c8=Q is stalemate after Rc4+ Qxc4, c8=R wins (the threat Ra8#). Started here, as the
    // opponent's longest defence does not always choose 5...Rd4.
    drill("saavedra", Rooks, "8/2P5/8/8/3r4/8/2K5/k7 w - - 0 1", Win),
    // Queen against a pawn on the seventh: a centre or knight pawn loses, a bishop or rook pawn
    // draws (stalemate in the corner; only Ka1 holds against the rook pawn). Queen against rook.
    drill("qp-centre", Queens, "K7/8/8/8/8/8/2kp4/7Q w - - 0 1", Win),
    drill("qp-knight", Queens, "K7/8/8/8/8/8/1pk5/7Q w - - 0 1", Win),
    drill("qp-bishop", Queens, "6K1/8/8/8/8/3Q4/2p5/1k6 b - - 0 1", Draw),
    drill("qp-rook", Queens, "6K1/8/8/8/8/1Q6/p7/1k6 b - - 0 1", Draw),
    drill("q-rook", Queens, "8/8/8/3k4/8/3r4/8/Q3K3 w - - 0 1", Win),
];

pub fn find(id: &str) -> Option<&'static Drill> {
    DRILLS.iter().find(|d| d.id == id)
}

/// A random position of a drill's material: your side (white or black, at random) to move, won,
/// at least `min` of your moves from mate on the tables' line. Falls back to the drill's own
/// position if none is found (it never happens with these materials).
pub fn random_position(tb: &Tablebase, d: &Drill, min: u32, seed: u64) -> Result<Chess, TbError> {
    let template = d.position().map_err(TbError::Probe)?;
    let strong = template.turn();
    let pieces: Vec<Role> = Role::ALL.into_iter().filter(|&r| r != Role::King).flat_map(|r| std::iter::repeat_n(r, (template.board().by_color(strong) & template.board().by_role(r)).count())).collect();
    let user = if mix(seed) & 1 == 0 { Color::White } else { Color::Black };
    for attempt in 0..20_000u64 {
        let mut r = mix(seed ^ attempt.wrapping_mul(0x9E37_79B9));
        let mut next = || {
            r = mix(r);
            Square::new((r % 64) as u32)
        };
        let mut board = Board::empty();
        let mut placed = true;
        for (role, color) in [(Role::King, user), (Role::King, !user)].into_iter().chain(pieces.iter().map(|&p| (p, user))) {
            let sq = next();
            if board.piece_at(sq).is_some() {
                placed = false;
                break;
            }
            board.set_piece_at(sq, Piece { color, role });
        }
        if !placed {
            continue;
        }
        let Ok(pos) = Chess::from_setup(Setup { board, turn: user, ..Setup::empty() }, CastlingMode::Standard) else { continue };
        if pos.is_game_over() || tb.result(&pos)? != Res::Win {
            continue;
        }
        if play::optimum(tb, &pos, Goal::Mate)?.is_some_and(|o| o >= min) {
            return Ok(pos);
        }
    }
    Ok(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_positions_legal() {
        let mut ids: Vec<&str> = DRILLS.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), DRILLS.len());
        for d in DRILLS {
            let p = d.position().unwrap_or_else(|e| panic!("{}: {e}", d.id));
            assert!(p.board().occupied().count() <= 5, "{}", d.id);
            assert!(!p.is_game_over(), "{}", d.id);
        }
    }
}
