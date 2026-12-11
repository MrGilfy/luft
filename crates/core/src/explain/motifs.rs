//! Motifs along a line: how one side wins material. Checked on the moves of the line (like a
//! puzzle tagger checks the solution), not guessed from a single position.

use serde::Serialize;
use shakmaty::{Bitboard, Chess, Color, Move, Position, Rank, Role, Square, attacks, san::SanPlus};

use super::{LOOKAHEAD, PieceAt, Walk, piece_at, see, value};

/// How material is won.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Motif {
    /// Taken at once by `by`. `defended`: the piece had a defender, but the piece taking it is
    /// worth less. `moved`: it is the piece the move played had just moved there.
    Hanging { piece: PieceAt, by: PieceAt, defended: bool, moved: bool },
    /// One move attacks two or more pieces (or the king and a piece); one of them is lost.
    Fork { by: PieceAt, targets: Vec<PieceAt>, check: bool },
    /// A line piece attacks a valuable piece (or the king) that has to move and uncovers the
    /// piece behind it.
    Skewer { by: PieceAt, front: PieceAt, behind: PieceAt },
    /// A move uncovers the attack of a line piece behind it. `check`: the move gives check.
    DiscoveredAttack { moved: PieceAt, by: PieceAt, target: PieceAt, check: bool },
    /// The lost piece could not move away: it shields the king (`absolute`) or a more
    /// valuable piece from a line piece.
    Pin { by: PieceAt, pinned: PieceAt, behind: PieceAt, absolute: bool },
    /// The piece lost was protected by `defender`, which `by` takes (or lures away: `lured`,
    /// the defender recaptures and no longer protects it).
    RemovesDefender { by: PieceAt, defender: PieceAt, target: PieceAt, lured: bool },
    /// A quiet move of `by` (where it stands before it) threatens `threat` (SAN), a double
    /// attack on the `targets`; meeting the threat costs the material.
    Threat { by: PieceAt, threat: String, targets: Vec<PieceAt> },
    /// The piece lost was only safe while `by` pinned `pinned` (the piece that takes it) to
    /// `behind`; the pin ends along the line (the motif move), and the piece falls.
    PinBreaks { by: PieceAt, pinned: PieceAt, behind: PieceAt, target: PieceAt },
    /// After a move of `by` (where it lands), the `piece` is attacked and every square it can
    /// go to loses it too.
    Trapped { piece: PieceAt, by: PieceAt },
}

impl Motif {
    /// Short name, as in the Lichess puzzle themes where one exists.
    pub fn id(&self) -> &'static str {
        match self {
            Motif::Hanging { .. } => "hangingPiece",
            Motif::Fork { .. } => "fork",
            Motif::Skewer { .. } => "skewer",
            Motif::DiscoveredAttack { check: true, .. } => "discoveredCheck",
            Motif::DiscoveredAttack { .. } => "discoveredAttack",
            Motif::Pin { .. } => "pin",
            Motif::RemovesDefender { lured: true, .. } => "deflection",
            Motif::RemovesDefender { .. } => "capturingDefender",
            Motif::Threat { .. } => "threat",
            Motif::PinBreaks { .. } => "pinBreaks",
            Motif::Trapped { .. } => "trappedPiece",
        }
    }

    /// Marks a hanging piece as the one the move played had just moved there.
    pub(crate) fn moved_from(self, played: Move) -> Motif {
        match self {
            Motif::Hanging { piece, by, defended, .. } => {
                let moved = piece.square == played.to().to_string();
                Motif::Hanging { piece, by, defended, moved }
            }
            other => other,
        }
    }
}

/// Captures and promotions after this many half-moves count only when the attacker's play up
/// to them is forcing; motifs behind captures that are not decisive count only before it.
pub const EARLY: usize = 4;

/// However forcing the play before it, a capture or promotion this deep in the line explains
/// nothing: about four moves of each side.
pub const FORCING_MAX: usize = 8;

/// Half-moves read for a pin that breaks: the capture it leads to may come a little after
/// [`LOOKAHEAD`], when the play up to it is forcing and the pin is there from the start.
pub const PIN_BREAKS_MAX: usize = LOOKAHEAD + 2;

/// What a side wins along a line.
pub(crate) struct Win {
    /// The piece lost on balance (the decisive capture).
    pub piece: PieceAt,
    pub square: Square,
    pub motif: Option<Motif>,
    /// Index of the decisive capture in the line.
    pub capture: usize,
    /// Index of the move that sets up the motif, if it is not the capture itself.
    pub motif_at: Option<usize>,
}

/// A capture in a line: the piece taken and where.
pub(crate) type Taken = (Role, Square);

/// The attacker's captures in a line, as (piece taken, square).
pub(crate) fn captures(walk: &Walk, attacker: Color) -> Vec<Taken> {
    attacker_moves(walk, attacker).filter_map(|i| walk.moves[i].capture().map(|r| (r, walk.moves[i].to()))).collect()
}

/// The decisive capture of `attacker` in the line and the motif behind it, or `None` when no
/// capture explains the material: the piece must stand on its square from the start of the
/// line, and the capture must come within the forcing part of it. Captures listed in `also`
/// happen in the line it is compared with as well, so they explain nothing. `amount`: the
/// material lost on balance, if known; the decisive capture is the one that fits it best.
pub(crate) fn win(walk: &Walk, attacker: Color, also: &[Taken], amount: Option<i32>) -> Option<Win> {
    let excluded = |i: usize| walk.moves[i].capture().is_some_and(|r| also.contains(&(r, walk.moves[i].to())));
    let decisive = decisive_captures(walk, attacker, amount, &excluded);
    let first = *decisive.first()?;
    let mut others: Vec<usize> = attacker_moves(walk, attacker)
        .filter(|&i| walk.moves[i].is_capture() && !decisive.contains(&i) && !excluded(i) && i < EARLY)
        .collect();
    others.sort_by_key(|&i| std::cmp::Reverse(walk.moves[i].capture().map_or(0, value)));
    // Pawns are won by plain captures, not named motifs, unless their defender was removed.
    let tactic = |k: usize| {
        if walk.moves[k].capture() == Some(Role::Pawn) {
            return removes_defender(walk, attacker, k);
        }
        fork(walk, attacker, k)
            .or_else(|| skewer(walk, attacker, k))
            .or_else(|| discovered(walk, attacker, k))
            .or_else(|| removes_defender(walk, attacker, k))
    };
    let pinned = |k: usize| if walk.moves[k].capture() == Some(Role::Pawn) { None } else { pin(walk, attacker, k) };
    // A fork, skewer or discovered attack behind a decisive capture; else a piece that can
    // simply be taken (a pin holding it is then not the point); else a pin; else such a motif
    // early behind another capture of the line.
    let (capture, motif, at) = if let Some((k, (m, at))) = decisive.iter().find_map(|&k| tactic(k).map(|f| (k, f))) {
        (k, Some(m), Some(at))
    } else if let Some((m, _)) = hanging(walk, attacker, first) {
        (first, Some(m), None)
    } else if let Some((k, (m, at))) = decisive.iter().find_map(|&k| pinned(k).map(|f| (k, f))) {
        (k, Some(m), Some(at))
    } else if let Some((k, (m, at))) = decisive.iter().find_map(|&k| trapped(walk, attacker, k).map(|f| (k, f))) {
        (k, Some(m), Some(at))
    } else if let Some((m, at)) = others.iter().find_map(|&k| tactic(k).or_else(|| pinned(k))) {
        (first, Some(m), Some(at))
    } else if let Some((m, at)) = threat(walk, attacker, first) {
        (first, Some(m), Some(at))
    } else {
        (first, None, None)
    };
    let square = walk.moves[capture].to();
    Some(Win { piece: piece_at(&walk.positions[capture], square)?, square, motif, capture, motif_at: at.filter(|&a| a != capture) })
}

/// The attacker's promotion within the forcing part of the line that is not taken at once: its
/// index.
pub(crate) fn promotion(walk: &Walk, attacker: Color) -> Option<usize> {
    attacker_moves(walk, attacker).find(|&i| {
        let m = walk.moves[i];
        m.is_promotion() && in_reach(walk, attacker, i) && !walk.moves.get(i + 1).is_some_and(|r| r.is_capture() && r.to() == m.to())
    })
}

/// Indices of the attacker's moves.
fn attacker_moves(walk: &Walk, attacker: Color) -> impl Iterator<Item = usize> + '_ {
    (0..walk.moves.len()).filter(move |&i| walk.positions[i].turn() == attacker)
}

/// A forcing move: a capture, a check, a promotion or a pawn to the seventh rank, or a direct
/// threat (the moved piece attacks a more valuable piece, or one it wins by exchange).
fn forcing(walk: &Walk, i: usize) -> bool {
    let m = walk.moves[i];
    let after = walk.after(i);
    if m.is_capture() || m.is_promotion() || after.is_check() {
        return true;
    }
    let mover = walk.positions[i].turn();
    if m.role() == Role::Pawn && m.to().rank() == mover.relative_rank(Rank::Seventh) {
        return true;
    }
    let board = after.board();
    let to = m.to();
    let Some(piece) = board.piece_at(to) else { return false };
    (board.attacks_from(to) & board.by_color(!mover))
        .into_iter()
        .any(|sq| board.role_at(sq).is_some_and(|r| r != Role::Pawn && (value(r) > value(piece.role) || see(board, to, sq) > 0)))
        || double_attack_threat(&walk.positions[i], after).is_some()
}

/// Pieces of the side not to move that a piece of the side to move on `to` attacks and that
/// are worth attacking: the king, a piece worth more than it, or one it wins by exchange.
fn worth_attacking(pos: &Chess, to: Square) -> Vec<Square> {
    let board = pos.board();
    let Some(piece) = board.piece_at(to) else { return Vec::new() };
    (board.attacks_from(to) & board.by_color(!piece.color))
        .into_iter()
        .filter(|&sq| board.role_at(sq).is_some_and(|r| r != Role::Pawn && (r == Role::King || value(r) > value(piece.role) || see(board, to, sq) > 0)))
        .collect()
}

/// After a quiet move (`before` → `after`): a move its side could play next that attacks two
/// pieces worth attacking, without being taken by a cheaper piece, and that it could not
/// play before. Returns that move (in the position with its side to move again) and the
/// pieces it would attack.
fn double_attack_threat(before: &Chess, after: &Chess) -> Option<(Chess, Move, Vec<Square>)> {
    if after.is_check() {
        return None;
    }
    let again = after.clone().swap_turn().ok()?;
    let side = again.turn();
    again.legal_moves().into_iter().find_map(|m| {
        if m.role() == Role::King || m.is_capture() && m.from().is_some_and(|f| see(again.board(), f, m.to()) < 0) {
            return None;
        }
        let mut next = again.clone();
        next.play_unchecked(m);
        let targets = worth_attacking(&next.clone().swap_turn().ok()?, m.to());
        if targets.len() < 2 {
            return None;
        }
        // Not taken at once by a cheaper piece.
        let board = next.board();
        if board.attacks_to(m.to(), !side, board.occupied()).into_iter().any(|sq| board.role_at(sq).is_some_and(|r| value(r) < value(m.role()))) {
            return None;
        }
        // The quiet move made it possible.
        if before.turn() == side && before.is_legal(m) {
            let mut was = before.clone();
            was.play_unchecked(m);
            if was.clone().swap_turn().is_ok_and(|w| worth_attacking(&w, m.to()).len() >= 2) {
                return None;
            }
        }
        Some((again.clone(), m, targets))
    })
}

/// The attacker's first move is quiet and threatens a double attack, and the capture at `k`
/// is what it comes to: it takes one of the pieces threatened, or takes on the square of the
/// threatening move.
fn threat(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let j = attacker_moves(walk, attacker).next()?;
    let m = walk.moves[j];
    if j >= k || m.is_capture() || m.is_promotion() {
        return None;
    }
    let (pos, threat, targets) = double_attack_threat(&walk.positions[j], walk.after(j))?;
    let taken = target_square(walk, k);
    // The piece that moved takes it itself: a plain attack, not a threat.
    if threat.to() != taken && !targets.contains(&taken) || walk.moves[k].from() == Some(m.to()) {
        return None;
    }
    let san = SanPlus::from_move(pos.clone(), threat).to_string();
    let mut next = pos;
    next.play_unchecked(threat);
    let targets = targets.into_iter().filter_map(|sq| piece_at(&next, sq)).collect();
    Some((Motif::Threat { by: piece_at(&walk.positions[j], m.from()?)?, threat: san, targets }, j))
}

/// The piece taken at `k` had a defender that the attacker took, or lured away with a capture
/// its defender had to answer; before that, taking the piece did not win, and at `k` it does.
fn removes_defender(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let taken = target_square(walk, k);
    let from = walk.moves[k].from()?;
    if see(walk.positions[k].board(), from, taken) <= 0 {
        return None;
    }
    for j in attacker_moves(walk, attacker).filter(|&j| j < k && walk.moves[j].is_capture()) {
        let before = &walk.positions[j];
        if !stays(walk, taken, j, k) && j + 1 < k {
            continue;
        }
        let board = before.board();
        // Taking it did not win before.
        let won_before = board.attacks_to(taken, attacker, board.occupied()).into_iter().any(|sq| board.color_at(sq) == Some(attacker) && see(board, sq, taken) > 0);
        if won_before {
            continue;
        }
        let at = walk.moves[j].to();
        let defends = |sq: Square| board.color_at(sq) == Some(!attacker) && board.attacks_from(sq).contains(taken);
        // Taken: the piece captured at j defended it, and taking it won nothing by itself
        // (taking a queen is the point on its own, not the removal of a defender).
        if defends(at) && walk.moves[j].from().is_some_and(|f| see(board, f, at) <= 0) {
            return Some((
                Motif::RemovesDefender { by: piece_at(before, walk.moves[j].from()?)?, defender: piece_at(before, at)?, target: piece_at(before, taken)?, lured: false },
                j,
            ));
        }
        // Lured: the recapture at j + 1 takes a defender away.
        if let Some(r) = walk.moves.get(j + 1)
            && j + 1 < k
            && r.is_capture()
            && r.to() == at
            && let Some(d) = r.from()
            && defends(d)
            && !walk.after(j + 1).board().attacks_from(at).contains(taken)
        {
            return Some((
                Motif::RemovesDefender { by: piece_at(before, walk.moves[j].from()?)?, defender: piece_at(before, d)?, target: piece_at(before, taken)?, lured: true },
                j,
            ));
        }
    }
    None
}

/// A capture of the attacker that a pin held back: the capturing piece was pinned to its king
/// at the start of the line (the capture left the pin line), the pin ends along the line, and
/// then the capture wins a piece. The play up to it is forcing. Read on a line of up to
/// [`PIN_BREAKS_MAX`] half-moves.
pub(crate) fn pin_breaks(walk: &Walk, attacker: Color) -> Option<Win> {
    let start = walk.positions.first()?;
    let board = start.board();
    let king = board.king_of(attacker)?;
    for k in attacker_moves(walk, attacker).filter(|&k| walk.moves[k].is_capture()) {
        if !attacker_moves(walk, attacker).take_while(|&i| i < k).all(|i| forcing(walk, i)) {
            return None;
        }
        let m = walk.moves[k];
        let (Some(p), t) = (m.from(), m.to()) else { continue };
        let role = m.capture()?;
        if value(role) < 3 || !stood_there(walk, k) || see(walk.positions[k].board(), p, t) <= 0 {
            continue;
        }
        if walk.moves[..k].iter().any(|x| x.from() == Some(p) || x.to() == p) || !board.attacks_from(p).contains(t) || attacks::aligned(king, p, t) {
            continue;
        }
        // The pinning slider at the start, and the move after which it no longer pins.
        let occupied = board.occupied();
        let Some(s) = (board.by_color(!attacker) & attacks::ray(king, p)).into_iter().find(|&s| {
            board.piece_at(s).is_some_and(|x| is_slider(x.role) && attacks::attacks(s, x, occupied ^ Bitboard::from(p)).contains(king))
                && (attacks::between(king, s) & occupied) == Bitboard::from(p)
        }) else {
            continue;
        };
        let Some(end) = (0..k).find(|&j| walk.moves[j].from() == Some(s) || walk.moves[j].to() == s) else { continue };
        let piece = piece_at(&walk.positions[k], t)?;
        return Some(Win {
            piece,
            square: t,
            motif: Some(Motif::PinBreaks { by: piece_at(start, s)?, pinned: piece_at(start, p)?, behind: piece_at(start, king)?, target: piece_at(start, t)? }),
            capture: k,
            motif_at: Some(end),
        });
    }
    None
}

/// Move `k` comes within the forcing part of the line: early, or with only forcing moves of the
/// attacker before it.
fn in_reach(walk: &Walk, attacker: Color, k: usize) -> bool {
    k < EARLY || (k < FORCING_MAX && attacker_moves(walk, attacker).take_while(|&i| i < k).all(|i| forcing(walk, i)))
}

/// The piece taken at `k` stood on its square from the start of the line, or got there by
/// taking something in an exchange of the line; not a piece that was only moved there during
/// the line (a pawn advanced in it, say).
fn stood_there(walk: &Walk, k: usize) -> bool {
    let m = walk.moves[k];
    let sq = m.to();
    let Some(role) = m.capture() else { return false };
    match walk.moves[..k].iter().rposition(|x| x.from() == Some(sq) || x.to() == sq) {
        Some(j) => walk.moves[j].to() == sq && walk.moves[j].is_capture() && walk.moves[j].role() == role && !walk.moves[j].is_promotion(),
        None => {
            let start = walk.positions[0].board();
            start.role_at(sq) == Some(role) && start.color_at(sq) == walk.positions[k].board().color_at(sq)
        }
    }
}

/// The attacker's captures that explain the material, earliest first. Trades cancel out: each
/// piece the defender takes cancels the attacker's capture of an equally valuable piece (the
/// nearest one). Of what is left, only pieces that stood there from the start and captures in
/// the forcing part count. With `amount`: the captures whose value is closest to it (on a tie
/// the earliest decides); otherwise the most valuable.
fn decisive_captures(walk: &Walk, attacker: Color, amount: Option<i32>, excluded: &dyn Fn(usize) -> bool) -> Vec<usize> {
    let mut mine: Vec<(i32, usize)> = Vec::new();
    let mut theirs: Vec<(i32, usize)> = Vec::new();
    for (i, m) in walk.moves.iter().enumerate() {
        let Some(role) = m.capture() else { continue };
        let side = if walk.positions[i].turn() == attacker { &mut mine } else { &mut theirs };
        side.push((value(role), i));
    }
    for (v, j) in theirs {
        if let Some(pos) = mine.iter().enumerate().filter(|(_, (w, _))| *w == v).min_by_key(|(_, (_, i))| i.abs_diff(j)).map(|(p, _)| p) {
            mine.remove(pos);
        }
    }
    mine.retain(|(_, i)| !excluded(*i) && stood_there(walk, *i) && in_reach(walk, attacker, *i));
    let top = match amount {
        Some(a) => mine.iter().min_by_key(|(v, i)| ((v - a).abs(), *i)).map(|(v, _)| *v),
        None => mine.iter().map(|(v, _)| *v).max(),
    };
    let Some(top) = top else { return Vec::new() };
    mine.into_iter().filter(|(v, _)| *v == top).map(|(_, i)| i).collect()
}

fn is_slider(role: Role) -> bool {
    matches!(role, Role::Bishop | Role::Rook | Role::Queen)
}

/// The square of the piece taken at `k`.
fn target_square(walk: &Walk, k: usize) -> Square {
    walk.moves[k].to()
}

/// Has the piece on `sq` stayed there from after move `j` until the capture at `k`?
fn stays(walk: &Walk, sq: Square, j: usize, k: usize) -> bool {
    walk.moves.get(j + 1..k).unwrap_or_default().iter().all(|m| m.from() != Some(sq) && m.to() != sq)
}

/// A move of the attacker (up to the capture) after which the moved piece attacks two or more
/// of the defender's pieces worth attacking, one of them the piece taken at `k`.
fn fork(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let taken = target_square(walk, k);
    for j in attacker_moves(walk, attacker).filter(|&j| j <= k) {
        let pos = walk.after(j);
        let to = walk.moves[j].to();
        let board = pos.board();
        let Some(forker) = board.piece_at(to) else { continue };
        if forker.color != attacker {
            continue;
        }
        let hits = board.attacks_from(to) & board.by_color(!attacker);
        let targets: Vec<Square> = hits
            .into_iter()
            .filter(|&sq| {
                let Some(role) = board.role_at(sq) else { return false };
                role != Role::Pawn && (role == Role::King || value(role) > value(forker.role) || see(board, to, sq) > 0)
            })
            .collect();
        if targets.len() < 2 || !targets.contains(&taken) || !(j == k || stays(walk, taken, j, k)) {
            continue;
        }
        // The capture itself is not the forking move unless the piece came there to fork.
        if j == k {
            continue;
        }
        let check = targets.iter().any(|&sq| board.role_at(sq) == Some(Role::King));
        let targets = targets.iter().filter_map(|&sq| piece_at(pos, sq)).collect();
        return Some((Motif::Fork { by: piece_at(pos, to)?, targets, check }, j));
    }
    None
}

/// A line piece that moved and attacks a king or more valuable piece, with the piece taken at
/// `k` behind it on the same line.
fn skewer(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let taken = target_square(walk, k);
    let taken_role = walk.positions[k].board().role_at(taken)?;
    for j in attacker_moves(walk, attacker).filter(|&j| j < k) {
        let pos = walk.after(j);
        let board = pos.board();
        let s = walk.moves[j].to();
        let Some(slider) = board.piece_at(s) else { continue };
        if !is_slider(slider.role) || !stays(walk, taken, j, k) {
            continue;
        }
        let occupied = board.occupied();
        for front in board.attacks_from(s) & board.by_color(!attacker) {
            let Some(front_role) = board.role_at(front) else { continue };
            if !(front_role == Role::King || value(front_role) > value(taken_role)) {
                continue;
            }
            // Behind the front piece, on the line from the slider through it.
            let through = attacks::attacks(s, slider, occupied ^ Bitboard::from(front));
            if through.contains(taken) && attacks::aligned(s, front, taken) && attacks::between(s, taken).contains(front) {
                return Some((
                    Motif::Skewer { by: piece_at(pos, s)?, front: piece_at(pos, front)?, behind: piece_at(pos, taken)? },
                    j,
                ));
            }
        }
    }
    None
}

/// A move that uncovers a line piece's attack on the piece taken at `k` (or on the king).
fn discovered(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let taken = target_square(walk, k);
    for j in attacker_moves(walk, attacker).filter(|&j| j < k) {
        let before = &walk.positions[j];
        let pos = walk.after(j);
        let m = walk.moves[j];
        let Some(from) = m.from() else { continue };
        let board = pos.board();
        for s in board.by_color(attacker) & !Bitboard::from(m.to()) {
            let Some(slider) = board.piece_at(s) else { continue };
            if !is_slider(slider.role) {
                continue;
            }
            let now = board.attacks_from(s);
            let was = before.board().attacks_from(s);
            let opened = now & !was & board.by_color(!attacker);
            for x in opened {
                if !attacks::between(s, x).contains(from) {
                    continue;
                }
                let on_king = board.role_at(x) == Some(Role::King);
                if x == taken && stays(walk, taken, j, k) || on_king {
                    // A discovered check is against the king; the piece it wins is named by the
                    // capture that follows.
                    let target = piece_at(pos, x)?;
                    return Some((
                        Motif::DiscoveredAttack { moved: piece_at(pos, m.to())?, by: piece_at(pos, s)?, target, check: pos.is_check() },
                        j,
                    ));
                }
            }
        }
    }
    None
}

/// The piece taken at `k` was pinned (to the king or a more valuable piece) while the attacker
/// went after it: before the attacker's first move, or by one of the attacker's moves.
fn pin(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let taken = target_square(walk, k);
    let taker = walk.moves[k].from()?;
    let mut candidates = Vec::new();
    if let Some(first) = attacker_moves(walk, attacker).find(|&j| j <= k && (j == k || stays(walk, taken, j, k))) {
        candidates.push((walk.positions[first].clone(), first, None));
    }
    for j in attacker_moves(walk, attacker).filter(|&j| j < k && stays(walk, taken, j, k)) {
        candidates.push((walk.after(j).clone(), j, Some(walk.moves[j].to())));
    }
    for (pos, at, moved) in candidates {
        let board = pos.board();
        let Some(taken_role) = board.role_at(taken) else { continue };
        let occupied = board.occupied();
        for s in board.by_color(attacker) {
            let Some(slider) = board.piece_at(s) else { continue };
            // The pinning slider is either the piece that just moved, or one already there.
            if !is_slider(slider.role) || !board.attacks_from(s).contains(taken) || moved.is_some_and(|m| m != s) {
                continue;
            }
            // The pinning slider takes the piece itself: a pin only when the piece was worth
            // more than the slider (it could not escape); otherwise it was simply attacked.
            if s == taker && stays(walk, s, at, k) && value(taken_role) <= value(slider.role) {
                continue;
            }
            let through = attacks::attacks(s, slider, occupied ^ Bitboard::from(taken)) & board.by_color(!attacker);
            for behind in through {
                if !attacks::between(s, behind).contains(taken) {
                    continue;
                }
                let Some(behind_role) = board.role_at(behind) else { continue };
                let absolute = behind_role == Role::King;
                if absolute || value(behind_role) > value(taken_role) {
                    return Some((
                        Motif::Pin { by: piece_at(&pos, s)?, pinned: piece_at(&pos, taken)?, behind: piece_at(&pos, behind)?, absolute },
                        at,
                    ));
                }
            }
        }
    }
    None
}

/// The piece taken at `k` (a piece, not a pawn) was trapped: a move of the attacker attacks it
/// (where it stands then) so that taking it wins, which it did not before, and none of its
/// moves gets it to safety
/// (every square it can go to loses it as well, unless it takes something worth as much). A
/// piece that only cannot move because it is pinned is a pin, not trapped.
fn trapped(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    let sq = target_square(walk, k);
    let role = walk.positions[k].board().role_at(sq)?;
    if matches!(role, Role::Pawn | Role::King) {
        return None;
    }
    // Taking the piece on `at` wins material for the attacker.
    let lost = |board: &shakmaty::Board, at: Square| (board.attacks_to(at, attacker, board.occupied())).into_iter().any(|f| see(board, f, at) > 0);
    attacker_moves(walk, attacker).filter(|&j| j < k).find_map(|j| {
        // Where the piece stands after the attacker's move: it may still flee (and be lost
        // on the square it flees to).
        let sq = walk.origin(k, sq, j + 1);
        let pos = walk.after(j);
        let board = pos.board();
        if pos.turn() == attacker || board.role_at(sq) != Some(role) || board.color_at(sq) == Some(attacker) || !lost(board, sq) || lost(walk.positions[j].board(), sq) {
            return None;
        }
        // Attacked through it to its king: that is a pin.
        let by = walk.moves[j].to();
        if let Some(king) = board.king_of(!attacker)
            && attacks::aligned(by, sq, king)
            && attacks::between(by, king) & board.occupied() == Bitboard::from(sq)
            && is_slider(board.role_at(by)?)
        {
            return None;
        }
        let escapes: Vec<Move> = pos.legal_moves().into_iter().filter(|m| m.from() == Some(sq)).collect();
        let reachable = board.attacks_from(sq) & !board.by_color(!attacker);
        if escapes.is_empty() && reachable.any() {
            return None;
        }
        let safe = escapes.iter().any(|m| {
            if m.capture().is_some_and(|c| value(c) >= value(role)) {
                return true;
            }
            let mut after = pos.clone();
            after.play_unchecked(*m);
            !lost(after.board(), m.to())
        });
        if safe {
            return None;
        }
        Some((Motif::Trapped { piece: piece_at(pos, sq)?, by: piece_at(pos, by)? }, j))
    })
}

/// The attacker's first move takes the piece, and the capture wins material outright.
fn hanging(walk: &Walk, attacker: Color, k: usize) -> Option<(Motif, usize)> {
    if attacker_moves(walk, attacker).next()? != k {
        return None;
    }
    let m = walk.moves[k];
    let pos = &walk.positions[k];
    let from = m.from()?;
    let board = pos.board();
    if see(board, from, m.to()) <= 0 {
        return None;
    }
    let defended = board.attacks_to(m.to(), !attacker, board.occupied()).any();
    Some((Motif::Hanging { piece: piece_at(pos, m.to())?, by: piece_at(pos, from)?, defended, moved: false }, k))
}
