//! Static exchange evaluation: the material result of a capture on one square when both sides
//! keep recapturing with their least valuable piece (x-ray attackers behind a piece join once it
//! is gone). Local and approximate (pins and checks are ignored): used to confirm a fact an
//! engine line already shows, never as the source of one.

use shakmaty::{Bitboard, Board, Role, Square};

use super::value;

/// The king counts high so that it recaptures only as the last piece.
fn worth(role: Role) -> i32 {
    if role == Role::King { 100 } else { value(role) }
}

/// Material won (in pawns) by moving the piece on `from` to `to`, capturing what stands there,
/// when both sides then recapture on `to` as long as it pays. Negative: the capture loses.
pub fn see(board: &Board, from: Square, to: Square) -> i32 {
    let Some(mover) = board.piece_at(from) else { return 0 };
    let mut gain = [0i32; 34];
    let mut depth = 0;
    gain[0] = board.role_at(to).map_or(0, value);
    let mut occupied = board.occupied();
    let mut side = mover.color;
    let mut attacker = from;
    let mut attacker_worth = worth(mover.role);
    loop {
        depth += 1;
        gain[depth] = attacker_worth - gain[depth - 1];
        occupied ^= Bitboard::from(attacker);
        side = !side;
        let attackers = board.attacks_to(to, side, occupied) & occupied;
        let Some((sq, role)) = least_valuable(board, attackers) else { break };
        // A king does not capture into a defended square.
        if role == Role::King && (board.attacks_to(to, !side, occupied ^ Bitboard::from(sq)) & occupied).any() {
            break;
        }
        attacker = sq;
        attacker_worth = worth(role);
        if depth + 1 >= gain.len() {
            break;
        }
    }
    while depth > 1 {
        depth -= 1;
        gain[depth - 1] = -(-gain[depth - 1]).max(gain[depth]);
    }
    gain[0]
}

fn least_valuable(board: &Board, attackers: Bitboard) -> Option<(Square, Role)> {
    attackers.into_iter().filter_map(|sq| board.role_at(sq).map(|r| (sq, r))).min_by_key(|(_, r)| worth(*r))
}
