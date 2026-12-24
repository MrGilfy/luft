//! What a move does in the position: facts for the opening lessons.
//!
//! The rest of this module explains mistakes and brilliant moves from the engine's lines; a
//! theory move loses and wins nothing, so it needs other facts: plain properties of the
//! position before and after the move (it develops a piece, attacks one, pins one, prepares
//! castling …). No engine and no text per line.
//!
//! **Only the position counts, never how the line goes on**: the same
//! position and move always get the same sentence. "Prepares d5" therefore means the pawn on d7
//! can now go to d5 with support, not that the line plays it; a gambit is a pawn that can be
//! taken for free, whether the line takes it or not. The only history used is the move before
//! (a recapture) and, for the lesson, how often a bare "develops" was said.
//!
//! For each move the most specific fact is said first, at most one more joins it, and a move
//! where nothing specific is found gets no sentence (only the move). Facts that are easy to get
//! wrong or to state half right are marked as doubts for a reader (pins, sacrifices, king
//! moves, checks).

use serde::Serialize;
use std::{collections::HashMap, sync::OnceLock};

use shakmaty::{Bitboard, CastlingMode, CastlingSide, Chess, Color, EnPassantMode, Move, Piece, Position, Role, Square, attacks, fen::Fen, san::SanPlus, uci::UciMove};

use super::{PieceAt, see, value};

/// One fact about a move.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Idea {
    /// A pawn that the other side can now take for free: a gambit.
    Gambit { piece: PieceAt },
    /// The other side's last move attacked a pawn of its own that can now be taken for free, and
    /// this move leaves it standing.
    LeavesEnPrise { target: PieceAt },
    /// Gives check.
    GivesCheck,
    /// Newly attacks the only defender of something it attacks: the knight on c6 that defends e5.
    AttacksDefender { target: PieceAt, defended: PieceAt },
    /// Answers a check by putting a piece in between.
    BlocksCheck,
    /// `again`: the other side has castled to the same wing already.
    Castles { long: bool, again: bool },
    /// Pins `piece` to the king or the queen behind it.
    Pins { piece: PieceAt, to: &'static str },
    TakesBack { piece: &'static str },
    Takes { piece: PieceAt },
    /// Lands where an enemy piece of the same kind attacks it, defended: a trade offered.
    OffersTrade { piece: &'static str },
    /// Leaves a square where it was attacked by something cheaper, or undefended.
    Retreats { piece: PieceAt },
    /// A bishop steps back along its diagonal before the other side can attack it there with a
    /// gain of time (`threats`, in SAN); `aims` the square it keeps aiming at (f7/f2), if any.
    StepsBackEarly { threats: Vec<String>, aims: Option<String> },
    /// With the centre closed, a piece newly covers its side's pawn break (`push`, f5 …).
    SupportsBreak { push: String, wing: &'static str },
    /// Newly attacks a piece worth more than the attacker, or an undefended one.
    AttacksPiece { target: PieceAt },
    /// Locks the pawns on the d- and e-files: each side's play moves to a wing (where its chain
    /// points).
    ClosesCentre { mine: &'static str, theirs: &'static str },
    /// Aims at f7 (f2) which only the king defends; `again` when it already did.
    AimsAt { square: String, again: bool },
    /// A bishop goes to g2/b2 (g7/b7) in front of its pawn on g3/b3: the long diagonal.
    Fianchetto { square: String },
    /// The pawn on g2/b2 (g7/b7) steps forward with the bishop still at home: a fianchetto next.
    PreparesFianchetto { square: String },
    /// A bishop leaves before a pawn of its own, one step from home, could shut its path.
    OutBefore { pawn_move: String },
    /// The pawn's next step would attack a piece already on the board.
    PreparesPushAgainst { push: String, target: PieceAt },
    /// Newly covers the square a pawn of its own can now go to from home, where the other side
    /// attacks it: the push gets support (c6 for …d5, Nbd2 for e4).
    Prepares { push: String },
    /// A flank pawn frees a square for a bishop of its own or the king.
    MakesRoom { square: String, piece: &'static str },
    /// A flank pawn newly covers a square an enemy knight or bishop could go to.
    KeepsOff { square: String, pieces: Vec<&'static str> },
    /// A piece newly covers a square in its own half an enemy knight could jump to.
    KeepsKnightOut { square: String, knight: PieceAt },
    /// Newly defends a piece or pawn that is attacked.
    Defends { target: PieceAt },
    /// A piece newly attacks an undefended pawn or a central one.
    AttacksPawn { target: PieceAt },
    /// A pawn attacks a pawn (a central one, or an undefended one).
    Challenges { target: PieceAt },
    /// Two pawns side by side on one rank in the centre.
    BroadCentre,
    TakesCentre { square: String },
    /// A pawn off the centre covers an empty central square.
    Covers { square: String },
    OpensLine { bishop: PieceAt },
    /// Newly supports a central pawn of its own that is not attacked.
    Supports { target: PieceAt },
    ClearsCastling { long: bool },
}

/// Why a sentence needs a reader's eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Doubt {
    /// A pin: its target and what it pins to are easy to get half right.
    Pin,
    /// Material offered or given: the sentence names the giving, not what comes back.
    Sacrifice,
    /// A king move other than castling.
    KingMove,
    /// A check: the reason for it is rarely the check.
    Check,
    /// A capture that is not a recapture: the sentence names only what is taken.
    Capture,
}

/// What a lesson says about one move.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveIdea {
    pub ply: usize,
    pub san: String,
    pub uci: String,
    /// The position before the move (FEN without the move counters).
    pub before: String,
    /// The key of a sentence written by hand (`data/openings/lesson-fixed.tsv`), where the rules
    /// would tell only half of it.
    pub fixed: Option<&'static str>,
    pub color: &'static str,
    /// The knight or bishop it brings out, if it does.
    pub develops: Option<&'static str>,
    pub main: Option<Idea>,
    pub second: Option<Idea>,
    /// For the board: what the sentence names, from the moved piece (UCI squares).
    pub arrow: Option<[String; 2]>,
    pub doubts: Vec<Doubt>,
    /// Every fact found, before the choice (for the report).
    pub all: Vec<Idea>,
}

const CENTRE: [Square; 4] = [Square::D4, Square::E4, Square::D5, Square::E5];

fn color_name(c: Color) -> &'static str {
    if c == Color::White { "white" } else { "black" }
}

fn role_of(name: &str) -> Role {
    match name {
        "pawn" => Role::Pawn,
        "knight" => Role::Knight,
        "bishop" => Role::Bishop,
        "rook" => Role::Rook,
        "queen" => Role::Queen,
        _ => Role::King,
    }
}

fn role_name(r: Role) -> &'static str {
    PieceAt::new(r, Color::White, Square::A1).piece
}

fn file_of(sq: Square) -> u32 {
    u32::from(sq) % 8
}

fn rank_of(sq: Square) -> u32 {
    u32::from(sq) / 8
}

fn at(file: u32, rank: u32) -> Option<Square> {
    (file < 8 && rank < 8).then(|| Square::new(file + 8 * rank))
}

/// One step forward for `color`.
fn ahead(sq: Square, color: Color, steps: u32) -> Option<Square> {
    let rank = rank_of(sq);
    let to = if color == Color::White { rank + steps } else { rank.checked_sub(steps)? };
    at(file_of(sq), to)
}

/// The rank of `color`'s pawns at home (1 or 6, counted from 0).
fn pawn_home(color: Color) -> u32 {
    if color == Color::White { 1 } else { 6 }
}

fn attackers(pos: &Chess, sq: Square, by: Color) -> Bitboard {
    pos.board().attacks_to(sq, by, pos.board().occupied())
}

fn attacked(pos: &Chess, sq: Square, by: Color) -> bool {
    attackers(pos, sq, by).any()
}

fn piece_attacks(pos: &Chess, sq: Square) -> Bitboard {
    pos.board().piece_at(sq).map_or(Bitboard::EMPTY, |p| attacks::attacks(sq, p, pos.board().occupied()))
}

fn can_castle(pos: &Chess, color: Color, side: CastlingSide) -> bool {
    let castles = pos.castles();
    castles.has(color, side) && (castles.path(color, side) & pos.board().occupied()).is_empty()
}

fn home(color: Color, role: Role) -> [Square; 2] {
    match (color, role) {
        (Color::White, Role::Knight) => [Square::B1, Square::G1],
        (Color::White, _) => [Square::C1, Square::F1],
        (Color::Black, Role::Knight) => [Square::B8, Square::G8],
        (Color::Black, _) => [Square::C8, Square::F8],
    }
}

fn flank(sq: Square) -> bool {
    matches!(file_of(sq), 0 | 1 | 6 | 7)
}

fn own_half(sq: Square, color: Color) -> bool {
    if color == Color::White { rank_of(sq) <= 3 } else { rank_of(sq) >= 4 }
}

/// Whether the piece on `sq` may not move away without exposing its king, or its queen to a
/// cheaper piece: a pinned piece does not really defend or capture.
fn pinned(pos: &Chess, sq: Square) -> bool {
    let board = pos.board();
    let Some(p) = board.piece_at(sq) else { return false };
    let enemy = board.by_color(!p.color) & (board.by_role(Role::Bishop) | board.by_role(Role::Rook) | board.by_role(Role::Queen));
    let behind = board.by_color(p.color) & (board.by_role(Role::King) | board.by_role(Role::Queen));
    for s in enemy {
        let slider = board.piece_at(s).expect("piece");
        for b in behind {
            if b == sq || !attacks::between(s, b).contains(sq) {
                continue;
            }
            let back = board.piece_at(b).expect("piece");
            if back.role == Role::Queen && value(slider.role) >= value(Role::Queen) {
                continue;
            }
            // The slider sees `b` once `sq` is gone, and nothing else stands between.
            let without = board.occupied().without(sq);
            if attacks::attacks(s, slider, without).contains(b) && (attacks::between(s, b) & without).is_empty() {
                return true;
            }
        }
    }
    false
}

/// Whether `by` can take the piece on `sq` and come out ahead (or take it undefended), with a
/// piece that is not pinned.
fn takes_for_free(pos: &Chess, sq: Square, by: Color) -> bool {
    attackers(pos, sq, by).into_iter().any(|a| !pinned(pos, a) && see(pos.board(), a, sq) > 0)
}

/// A line of the game: the positions (before each move and after the last) and the moves.
struct Line {
    positions: Vec<Chess>,
    moves: Vec<Move>,
    sans: Vec<String>,
}

fn replay(uci: &[String]) -> Result<Line, String> {
    let mut pos = Chess::default();
    let mut line = Line { positions: vec![pos.clone()], moves: Vec::new(), sans: Vec::new() };
    for (i, u) in uci.iter().enumerate() {
        let m = u
            .parse::<UciMove>()
            .ok()
            .and_then(|m| m.to_move(&pos).ok())
            .ok_or_else(|| format!("illegal move {u} at half-move {}", i + 1))?;
        line.sans.push(SanPlus::from_move(pos.clone(), m).to_string());
        pos.play_unchecked(m);
        line.moves.push(m);
        line.positions.push(pos.clone());
    }
    Ok(line)
}

/// The d- and e-file pawns of both sides locked head to head: for each side the wing its chain
/// points to (its most advanced locked pawn on the d-file: the queenside), and that pawn.
fn locked_centre(pos: &Chess) -> Option<[(&'static str, Square); 2]> {
    let board = pos.board();
    let mut fronts: [Option<Square>; 2] = [None, None];
    for color in [Color::White, Color::Black] {
        let mut best: Option<Square> = None;
        for file in [3, 4] {
            let pawns = board.by_color(color) & board.by_role(Role::Pawn);
            let locked = pawns.into_iter().find(|&s| {
                file_of(s) == file && ahead(s, color, 1).is_some_and(|f| board.piece_at(f) == Some(Piece { color: !color, role: Role::Pawn }))
            })?;
            let further = |a: Square, b: Square| if color == Color::White { rank_of(a) > rank_of(b) } else { rank_of(a) < rank_of(b) };
            if best.is_none_or(|b| further(locked, b)) {
                best = Some(locked);
            }
        }
        fronts[usize::from(color == Color::Black)] = best;
    }
    let wing = |s: Square| if file_of(s) == 3 { "queenside" } else { "kingside" };
    let (w, b) = (fronts[0]?, fronts[1]?);
    Some([(wing(w), w), (wing(b), b)])
}

/// Quiet moves the other side could make in the position before the move (as if it were their
/// turn) with a knight or a pawn that would attack `sq`, onto a square that is safe enough.
fn tempo_threats(before: &Chess, sq: Square) -> Vec<String> {
    let mut setup = before.to_setup(EnPassantMode::Legal);
    setup.swap_turn();
    let Ok(pos) = setup.position::<Chess>(CastlingMode::Standard) else { return Vec::new() };
    let them = pos.turn();
    let mut found: Vec<(u8, String)> = Vec::new();
    for m in pos.legal_moves() {
        if m.is_capture() || !matches!(m.role(), Role::Knight | Role::Pawn) {
            continue;
        }
        let to = m.to();
        if attacked(&pos, to, !them) && !attacked(&pos, to, them) {
            continue;
        }
        let mut next = pos.clone();
        next.play_unchecked(m);
        if piece_attacks(&next, to).contains(sq) {
            let san = SanPlus::from_move(pos.clone(), m).to_string();
            let san = if them == Color::Black { format!("…{san}") } else { san };
            found.push((u8::from(m.role() == Role::Pawn), san));
        }
    }
    found.sort();
    found.into_iter().map(|(_, s)| s).take(3).collect()
}

/// Every fact about move `i` of the line, in no particular order. Only the position before and
/// after the move (and the move before, for a recapture) are read.
fn facts(line: &Line, i: usize) -> Vec<Idea> {
    let before = &line.positions[i];
    let after = &line.positions[i + 1];
    let mv = line.moves[i];
    let me = before.turn();
    let them = !me;
    let mut out = Vec::new();
    if let Move::Castle { king, rook } = mv {
        let long = rook.file() < king.file();
        // "As well": the other king already sits on that wing, castled (no rights left).
        let their_king = after.board().king_of(them);
        let wing_file = if long { 2 } else { 6 };
        let again = !after.castles().has_color(them) && their_king.is_some_and(|k| file_of(k) == wing_file && rank_of(k) == if them == Color::White { 0 } else { 7 });
        return vec![Idea::Castles { long, again }];
    }
    let from = mv.from().expect("not a drop");
    let to = mv.to();
    let role = mv.role();
    let piece = Piece { color: me, role };
    let captured = mv.capture();
    if before.is_check() && role != Role::King && captured.is_none() {
        out.push(Idea::BlocksCheck);
    }
    if let Some(c) = captured {
        let recapture = i > 0 && line.moves[i - 1].to() == to && line.moves[i - 1].is_capture();
        out.push(if recapture { Idea::TakesBack { piece: role_name(c) } } else { Idea::Takes { piece: PieceAt::new(c, them, to) } });
    }
    // A gambit: the moved pawn can be taken for free.
    if role == Role::Pawn && captured.is_none() && !attacked(after, to, me) && takes_for_free(after, to, them) {
        out.push(Idea::Gambit { piece: PieceAt::new(role, me, to) });
    }
    // A pawn of its own left to be taken: the other side's last move attacked it (it was safe
    // before that move), and this move neither saves nor defends it.
    if !before.is_check() && i > 0 {
        let earlier = &line.positions[i - 1];
        for s in after.board().by_color(me) & after.board().by_role(Role::Pawn) {
            let was_safe = earlier.board().piece_at(s) != Some(Piece { color: me, role: Role::Pawn }) || !takes_for_free(earlier, s, them);
            if s != to && was_safe && !attacked(after, s, me) && takes_for_free(before, s, them) && takes_for_free(after, s, them) {
                out.push(Idea::LeavesEnPrise { target: PieceAt::new(Role::Pawn, me, s) });
                break;
            }
        }
    }
    // Pins against the king or the queen.
    if matches!(role, Role::Bishop | Role::Rook | Role::Queen) {
        let occupied = after.board().occupied();
        for t in attacks::attacks(to, piece, occupied) {
            let Some(tp) = after.board().piece_at(t) else { continue };
            if tp.color != them || matches!(tp.role, Role::King | Role::Pawn) {
                continue;
            }
            for b in attacks::attacks(to, piece, occupied.without(t)) {
                let Some(bp) = after.board().piece_at(b) else { continue };
                if b != t && bp.color == them && (bp.role == Role::King || (bp.role == Role::Queen && tp.role != Role::Queen)) && attacks::between(to, b).contains(t) {
                    out.push(Idea::Pins { piece: PieceAt::new(tp.role, them, t), to: role_name(bp.role) });
                }
            }
        }
    }
    // A trade offered.
    if captured.is_none() && role != Role::Pawn && role != Role::King {
        let same = (attackers(after, to, them) & after.board().by_role(role)).any();
        if same && attacked(after, to, me) {
            out.push(Idea::OffersTrade { piece: role_name(role) });
        }
    }
    if after.is_check() {
        out.push(Idea::GivesCheck);
    }
    let now = piece_attacks(after, to);
    let was = if role == Role::Pawn { Bitboard::EMPTY } else { attacks::attacks(from, piece, before.board().occupied()) };
    // The only defender of something it attacks (its own pieces' attacks counted after the move).
    let mine_attack = |s: Square| attacked(after, s, me);
    for t in now {
        if was.contains(t) {
            continue;
        }
        let Some(tp) = after.board().piece_at(t) else { continue };
        if tp.color != them || tp.role == Role::King {
            continue;
        }
        let guards = attacks::attacks(t, tp, after.board().occupied());
        let defended = guards.into_iter().find(|&d| {
            after.board().piece_at(d).is_some_and(|dp| dp.color == them && dp.role != Role::King)
                && mine_attack(d)
                && attackers(after, d, them).count() == 1
        });
        if let Some(d) = defended {
            let dp = after.board().piece_at(d).expect("piece");
            out.push(Idea::AttacksDefender { target: PieceAt::new(tp.role, them, t), defended: PieceAt::new(dp.role, them, d) });
            break;
        }
    }
    // A retreat from an attack, or a bishop stepping back along its diagonal before it is hit.
    let weak = if me == Color::White { Square::F7 } else { Square::F2 };
    let aims_weak = |pos: &Chess, s: Square| {
        piece_attacks(pos, s).contains(weak) && {
            let defs = attackers(pos, weak, them);
            defs.count() == 1 && defs.into_iter().all(|d| pos.board().piece_at(d).is_some_and(|p| p.role == Role::King))
        }
    };
    if role != Role::Pawn && role != Role::King {
        let threats = attackers(before, from, them);
        let cheaper = threats.into_iter().any(|s| before.board().piece_at(s).is_some_and(|p| value(p.role) < value(role)));
        if cheaper || (threats.any() && !attacked(before, from, me)) {
            out.push(Idea::Retreats { piece: PieceAt::new(role, me, to) });
        } else if role == Role::Bishop
            && !threats.any()
            && now.contains(from)
            && captured.is_none()
            && !home(me, Role::Bishop).contains(&from)
            && if me == Color::White { rank_of(to) < rank_of(from) } else { rank_of(to) > rank_of(from) }
        {
            let tempo = tempo_threats(before, from);
            if !tempo.is_empty() {
                // It keeps aiming at f7 (f2) where a piece of theirs stands, defended or not.
                let aims = (piece_attacks(after, to).contains(weak) && after.board().piece_at(weak).is_some_and(|p| p.color == them)).then(|| weak.to_string());
                out.push(Idea::StepsBackEarly { threats: tempo, aims });
            }
        }
    }
    // New attacks and defences.
    for t in now {
        if was.contains(t) {
            continue;
        }
        let Some(tp) = after.board().piece_at(t) else { continue };
        if tp.role == Role::King {
            continue;
        }
        if tp.color == them {
            let defended = attacked(after, t, them);
            if tp.role != Role::Pawn && (value(tp.role) > value(role) || !defended) {
                out.push(Idea::AttacksPiece { target: PieceAt::new(tp.role, them, t) });
            } else if tp.role == Role::Pawn && (!defended || CENTRE.contains(&t)) {
                let target = PieceAt::new(Role::Pawn, them, t);
                out.push(if role == Role::Pawn { Idea::Challenges { target } } else { Idea::AttacksPawn { target } });
            }
        } else if attacked(after, t, them) {
            out.push(Idea::Defends { target: PieceAt::new(tp.role, me, t) });
        } else if tp.role == Role::Pawn && CENTRE.contains(&t) {
            out.push(Idea::Supports { target: PieceAt::new(Role::Pawn, me, t) });
        }
    }
    // f7 (f2) which only the king defends.
    if matches!(role, Role::Bishop | Role::Queen) && aims_weak(after, to) {
        out.push(Idea::AimsAt { square: weak.to_string(), again: was.contains(weak) });
    }
    // A fianchetto.
    if role == Role::Bishop && home(me, Role::Bishop).contains(&from) && flank(to) && rank_of(to) == pawn_home(me) {
        let pawn = ahead(to, me, 1).and_then(|s| after.board().piece_at(s));
        if pawn == Some(Piece { color: me, role: Role::Pawn }) {
            out.push(Idea::Fianchetto { square: to.to_string() });
        }
    }
    // A bishop out before a pawn one step from home could shut its path.
    if role == Role::Bishop && home(me, Role::Bishop).contains(&from) {
        for x in attacks::between(from, to) {
            // The square one step in front of a pawn of its own at home.
            let pawn_from = ahead(x, !me, 1);
            if pawn_from.is_some_and(|p| rank_of(p) == pawn_home(me) && after.board().piece_at(p) == Some(Piece { color: me, role: Role::Pawn })) {
                out.push(Idea::OutBefore { pawn_move: x.to_string() });
                break;
            }
        }
    }
    // The centre locked: each side's play goes to the wing its chain points to; a piece that
    // newly covers its side's break there.
    let locked_after = locked_centre(after);
    if role == Role::Pawn
        && let Some([w, b]) = locked_after
        && locked_centre(before).is_none()
    {
        let (mine, theirs) = if me == Color::White { (w.0, b.0) } else { (b.0, w.0) };
        out.push(Idea::ClosesCentre { mine, theirs });
    }
    if let Some([w, b]) = locked_after
        && !matches!(role, Role::Pawn | Role::King)
    {
        let (wing, front) = if me == Color::White { w } else { b };
        let file = if wing == "kingside" { 5 } else { 2 };
        if let Some(brk) = at(file, rank_of(front))
            && now.contains(brk)
            && !was.contains(brk)
            && (after.board().by_color(me) & after.board().by_role(Role::Pawn)).into_iter().any(|p| file_of(p) == file)
        {
            out.push(Idea::SupportsBreak { push: brk.to_string(), wing });
        }
    }
    // Pushes prepared: a central square a pawn of its own can now reach from home, attacked by
    // the other side, newly covered by this move.
    for &x in &CENTRE {
        if !own_half_or_front(x, me) || after.board().piece_at(x).is_some() || !now.contains(x) || was.contains(x) || !attacked(after, x, them) {
            continue;
        }
        // Support for the push: a pawn of its own covers the square (after …exd4 cxd4 a pawn
        // stays in the centre), or as many pieces of its own cover it as attack it.
        let own = attackers(after, x, me);
        let by_pawn = (own & after.board().by_role(Role::Pawn)).any();
        if !by_pawn && own.count() < attackers(after, x, them).count() {
            continue;
        }
        let Some(start) = at(file_of(x), pawn_home(me)) else { continue };
        let middle = ahead(start, me, 1);
        let reaches = ahead(start, me, 2) == Some(x) || middle == Some(x);
        if start != from
            && reaches
            && after.board().piece_at(start) == Some(Piece { color: me, role: Role::Pawn })
            && middle.is_some_and(|m| m == x || after.board().piece_at(m).is_none())
        {
            out.push(Idea::Prepares { push: x.to_string() });
        }
    }
    // Pawn moves.
    if role == Role::Pawn && captured.is_none() {
        if CENTRE.contains(&to) {
            // Two pawns side by side on one rank (d4 and e4), not d4 and e5.
            let pawn = Some(Piece { color: me, role: Role::Pawn });
            let beside = CENTRE.iter().any(|&s| s != to && rank_of(s) == rank_of(to) && after.board().piece_at(s) == pawn);
            out.push(if beside { Idea::BroadCentre } else { Idea::TakesCentre { square: to.to_string() } });
        }
        for s in after.board().by_color(me) & after.board().by_role(Role::Bishop) {
            if piece_attacks(after, s).count() >= piece_attacks(before, s).count() + 2 {
                out.push(Idea::OpensLine { bishop: PieceAt::new(Role::Bishop, me, s) });
            }
        }
        if !CENTRE.contains(&to) {
            for &c in &CENTRE {
                if now.contains(c) && after.board().piece_at(c).is_none() {
                    out.push(Idea::Covers { square: c.to_string() });
                }
            }
        }
        // g3/b3 (g6/b6) with the bishop at home: a fianchetto next.
        let one_step = rank_of(from) == pawn_home(me) && ahead(from, me, 1) == Some(to);
        let fianchetto = matches!(file_of(from), 1 | 6)
            && one_step
            && home(me, Role::Bishop).iter().any(|&h| after.board().piece_at(h) == Some(Piece { color: me, role: Role::Bishop }) && attacks::attacks(h, Piece { color: me, role: Role::Bishop }, after.board().occupied()).contains(from));
        if fianchetto {
            out.push(Idea::PreparesFianchetto { square: from.to_string() });
        } else if flank(from) && one_step {
            // The freed square, for a bishop of its own or the king.
            let user = (after.board().by_color(me) & (after.board().by_role(Role::Bishop) | after.board().by_role(Role::King)))
                .into_iter()
                .find(|&s| piece_attacks(after, s).contains(from));
            if let Some(u) = user {
                out.push(Idea::MakesRoom { square: from.to_string(), piece: role_name(after.board().piece_at(u).expect("piece").role) });
            }
        }
        // A flank pawn's next step would attack a piece already there (h4 before h5 against the
        // bishop on g6); a central pawn's next step is rarely the point of its move.
        if let Some(next) = ahead(to, me, 1)
            && flank(to)
            && after.board().piece_at(next).is_none()
        {
            let hits = attacks::attacks(next, piece, after.board().occupied());
            if let Some(t) = hits.into_iter().find(|&t| after.board().piece_at(t).is_some_and(|tp| tp.color == them && tp.role != Role::Pawn && tp.role != Role::King)) {
                let tp = after.board().piece_at(t).expect("piece");
                out.push(Idea::PreparesPushAgainst { push: next.to_string(), target: PieceAt::new(tp.role, them, t) });
            }
        }
        if flank(to) {
            let before_att = attacks::attacks(from, piece, before.board().occupied());
            for t in now {
                if before_att.contains(t) || after.board().piece_at(t).is_some() {
                    continue;
                }
                let mut pieces: Vec<&'static str> = Vec::new();
                for s in after.board().by_color(them) & (after.board().by_role(Role::Knight) | after.board().by_role(Role::Bishop)) {
                    if piece_attacks(after, s).contains(t) {
                        let n = role_name(after.board().piece_at(s).expect("piece").role);
                        if !pieces.contains(&n) {
                            pieces.push(n);
                        }
                    }
                }
                if !pieces.is_empty() {
                    out.push(Idea::KeepsOff { square: t.to_string(), pieces });
                }
            }
        }
    }
    // A piece keeping an enemy knight out of a square in its own half.
    if !matches!(role, Role::Pawn | Role::King) && captured.is_none() {
        for t in now {
            if was.contains(t) || after.board().piece_at(t).is_some() || !own_half(t, me) || attacked(before, t, me) {
                continue;
            }
            let knight = (after.board().by_color(them) & after.board().by_role(Role::Knight)).into_iter().find(|&s| piece_attacks(after, s).contains(t));
            if let Some(k) = knight {
                out.push(Idea::KeepsKnightOut { square: t.to_string(), knight: PieceAt::new(Role::Knight, them, k) });
                break;
            }
        }
    }
    // Castling now possible.
    for (side, long) in [(CastlingSide::KingSide, false), (CastlingSide::QueenSide, true)] {
        if !can_castle(before, me, side) && can_castle(after, me, side) {
            out.push(Idea::ClearsCastling { long });
        }
    }
    out
}

/// The central squares a side pushes its own pawns to: d4/e4 for White, d5/e5 for Black.
fn own_half_or_front(sq: Square, color: Color) -> bool {
    rank_of(sq) == if color == Color::White { 3 } else { 4 }
}

/// The order of preference: the most specific first.
fn rank(idea: &Idea) -> u8 {
    match idea {
        Idea::BlocksCheck => 0,
        Idea::Castles { .. } => 1,
        Idea::Pins { .. } => 2,
        Idea::TakesBack { .. } => 3,
        Idea::Takes { .. } => 4,
        Idea::OffersTrade { .. } => 5,
        Idea::SupportsBreak { .. } => 6,
        Idea::Retreats { .. } => 7,
        Idea::StepsBackEarly { .. } => 7,
        Idea::AttacksPiece { .. } => 8,
        Idea::ClosesCentre { .. } => 9,
        Idea::AttacksDefender { .. } => 9,
        Idea::AimsAt { again: false, .. } => 10,
        // Defending what is attacked comes before plans.
        Idea::Defends { .. } => 11,
        Idea::Fianchetto { .. } => 12,
        Idea::GivesCheck => 12,
        Idea::OutBefore { .. } => 13,
        Idea::PreparesFianchetto { .. } => 14,
        Idea::MakesRoom { piece: "king", .. } => 27,
        Idea::MakesRoom { .. } => 15,
        Idea::KeepsOff { .. } => 16,
        Idea::AttacksPawn { .. } => 17,
        Idea::Challenges { .. } => 18,
        Idea::BroadCentre => 19,
        Idea::Prepares { .. } => 20,
        Idea::PreparesPushAgainst { .. } => 21,
        Idea::Gambit { .. } => 22,
        Idea::LeavesEnPrise { .. } => 23,
        Idea::TakesCentre { .. } => 24,
        Idea::Covers { .. } => 25,
        Idea::KeepsKnightOut { .. } => 26,
        Idea::OpensLine { .. } => 28,
        Idea::Supports { .. } => 29,
        Idea::ClearsCastling { .. } => 30,
        Idea::AimsAt { again: true, .. } => 31,
    }
}

/// Facts that may join the main one as a second clause.
fn joins(idea: &Idea) -> bool {
    matches!(
        idea,
        Idea::AttacksPiece { .. }
            | Idea::AimsAt { again: false, .. }
            | Idea::Defends { .. }
            | Idea::OffersTrade { .. }
            | Idea::OpensLine { .. }
            | Idea::Challenges { .. }
            | Idea::Covers { .. }
            | Idea::Gambit { .. }
            | Idea::LeavesEnPrise { .. }
            | Idea::ClosesCentre { .. }
            | Idea::AttacksPawn { .. }
            | Idea::PreparesFianchetto { .. }
    )
}

/// The squares an arrow shows for a fact (from the moved piece's square).
fn arrow(idea: &Idea, to: Square) -> Option<[String; 2]> {
    let target = match idea {
        Idea::Pins { piece, .. } => &piece.square,
        Idea::AttacksDefender { target, .. } => &target.square,
        Idea::AttacksPiece { target } | Idea::AttacksPawn { target } | Idea::Challenges { target } | Idea::Defends { target } => &target.square,
        Idea::AimsAt { square, .. } | Idea::KeepsOff { square, .. } | Idea::KeepsKnightOut { square, .. } => square,
        Idea::Prepares { push } | Idea::SupportsBreak { push, .. } => push,
        Idea::StepsBackEarly { aims: Some(square), .. } => square,
        _ => return None,
    };
    Some([to.to_string(), target.clone()])
}

type Fixed = HashMap<(String, String), (&'static str, bool)>;

/// Moves with a sentence written by hand: by position (FEN without the move counters) and move
/// (UCI), the sentence's key and whether it is the learner's move. It is said in every line that
/// reaches the position.
fn fixed() -> &'static Fixed {
    static FIXED: OnceLock<Fixed> = OnceLock::new();
    FIXED.get_or_init(|| {
        include_str!("../../data/openings/lesson-fixed.tsv")
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some(((f.next()?.to_owned(), f.next()?.to_owned()), (f.next()?, f.next()? == "yours")))
            })
            .collect()
    })
}

/// A position as the list of fixed sentences keys it: FEN without the move counters.
fn key(pos: &Chess) -> String {
    let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
    fen.split(' ').take(4).collect::<Vec<_>>().join(" ")
}

/// "Develops" alone at most this often per side in a lesson; after that such a move gets no
/// sentence.
pub const DEVELOPS_ALONE: usize = 2;

/// The facts of every move of a line from the start position (UCI moves), chosen for a lesson.
pub fn line_ideas(uci: &[String]) -> Result<Vec<MoveIdea>, String> {
    let line = replay(uci)?;
    let mut out = Vec::new();
    let mut alone = [0usize; 2];
    for i in 0..line.moves.len() {
        let mv = line.moves[i];
        let me = line.positions[i].turn();
        let mut all = facts(&line, i);
        // Covering the square of the push it prepares says the same twice.
        let prepared: Vec<String> = all.iter().filter_map(|x| if let Idea::Prepares { push } = x { Some(push.clone()) } else { None }).collect();
        all.retain(|x| !matches!(x, Idea::Covers { square } if prepared.contains(square)));
        // A fianchetto says more than the castling it clears.
        if all.iter().any(|x| matches!(x, Idea::Fianchetto { .. })) {
            all.retain(|x| !matches!(x, Idea::ClearsCastling { .. }));
        }
        let develops = (matches!(mv.role(), Role::Knight | Role::Bishop) && mv.from().is_some_and(|f| home(me, mv.role()).contains(&f))).then(|| role_name(mv.role()));
        let mut sorted = all.clone();
        let weight = |x: &Idea| match x {
            Idea::Defends { target } | Idea::AttacksPiece { target } | Idea::AttacksPawn { target } => {
                let sq: Square = target.square.parse().expect("square");
                -(value(role_of(target.piece)) * 2 + i32::from(CENTRE.contains(&sq)))
            }
            _ => 0,
        };
        sorted.sort_by_key(|x| (rank(x), weight(x)));
        // One of each kind.
        sorted.dedup_by(|a, b| std::mem::discriminant(a) == std::mem::discriminant(b));
        let before = key(&line.positions[i]);
        let uci = mv.to_uci(CastlingMode::Standard).to_string();
        let by_hand = fixed().get(&(before.clone(), uci.clone())).map(|f| f.0);
        let main = if by_hand.is_some() { None } else { sorted.first().cloned() };
        let second = if by_hand.is_some() { None } else { sorted.iter().skip(1).find(|x| joins(x)).cloned() };
        let side = usize::from(me == Color::Black);
        let say_develops = by_hand.is_none() && match (&main, develops) {
            (None, Some(_)) => {
                alone[side] += 1;
                alone[side] <= DEVELOPS_ALONE
            }
            _ => develops.is_some(),
        };
        let mut doubts = Vec::new();
        if all.iter().any(|x| matches!(x, Idea::Pins { .. })) {
            doubts.push(Doubt::Pin);
        }
        let to = mv.to();
        let after = &line.positions[i + 1];
        let hangs = !matches!(mv, Move::Castle { .. }) && mv.role() != Role::King && takes_for_free(after, to, !me);
        if all.iter().any(|x| matches!(x, Idea::Gambit { .. } | Idea::LeavesEnPrise { .. })) || (hangs && mv.capture().is_none_or(|c| value(c) < value(mv.role()))) {
            doubts.push(Doubt::Sacrifice);
        }
        if mv.role() == Role::King && !matches!(mv, Move::Castle { .. }) {
            doubts.push(Doubt::KingMove);
        }
        if line.sans[i].contains('+') {
            doubts.push(Doubt::Check);
        }
        if matches!(main, Some(Idea::Takes { .. })) {
            doubts.push(Doubt::Capture);
        }
        out.push(MoveIdea {
            ply: i + 1,
            san: line.sans[i].clone(),
            uci,
            before,
            fixed: by_hand,
            color: color_name(me),
            develops: if say_develops { develops } else { None },
            arrow: main.as_ref().and_then(|m| arrow(m, to)),
            main,
            second,
            doubts,
            all,
        });
    }
    Ok(out)
}

/// What one move does in a game, for the review's coach: the coach
/// says it in words after a good move, and after a mistake what the better
/// move would have done or what the other side's best reply does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Does {
    pub uci: String,
    /// The knight or bishop it brings out from home, if it does.
    pub develops: Option<&'static str>,
    /// Its facts, the most specific first, one of each kind; none where the rules
    /// would tell only half of it (`lesson-fixed.tsv`).
    pub ideas: Vec<Idea>,
    /// It threatens mate in one: were it the mover's turn again, a move would mate.
    pub threatens_mate: bool,
}

/// One move of a game: what it does, and for the other moves asked for what they would do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameIdeas {
    pub ply: usize,
    pub played: Option<Does>,
    /// The engine's best move instead of it.
    pub best: Option<Does>,
    /// The other side's best reply to it.
    pub reply: Option<Does>,
}

/// The facts of one move after `prev` (the move before, for a recapture and a pawn left
/// standing) from `before`, `earlier` the position before `prev`.
fn does_of(earlier: Option<&Chess>, prev: Option<Move>, before: &Chess, mv: Move) -> Does {
    let mut after = before.clone();
    after.play_unchecked(mv);
    let (positions, moves, i) = match (earlier, prev) {
        (Some(e), Some(p)) => (vec![e.clone(), before.clone(), after.clone()], vec![p, mv], 1),
        _ => (vec![before.clone(), after.clone()], vec![mv], 0),
    };
    let sans = moves.iter().map(|_| String::new()).collect();
    let line = Line { positions, moves, sans };
    let me = before.turn();
    let uci = mv.to_uci(CastlingMode::Standard).to_string();
    let half = fixed().contains_key(&(key(before), uci.clone()));
    let mut ideas = if half { Vec::new() } else { facts(&line, i) };
    let prepared: Vec<String> = ideas.iter().filter_map(|x| if let Idea::Prepares { push } = x { Some(push.clone()) } else { None }).collect();
    ideas.retain(|x| !matches!(x, Idea::Covers { square } if prepared.contains(square)));
    ideas.sort_by_key(rank);
    ideas.dedup_by(|a, b| std::mem::discriminant(a) == std::mem::discriminant(b));
    let develops = (!half && matches!(mv.role(), Role::Knight | Role::Bishop) && mv.from().is_some_and(|f| home(me, mv.role()).contains(&f))).then(|| role_name(mv.role()));
    Does { uci, develops, ideas, threatens_mate: threatens_mate(&after) }
}

/// Whether the side that just moved could mate at once were it its turn again.
fn threatens_mate(after: &Chess) -> bool {
    if after.is_check() {
        return false;
    }
    let Ok(again) = after.clone().swap_turn() else { return false };
    again.legal_moves().into_iter().any(|m| {
        let mut p = again.clone();
        p.play_unchecked(m);
        p.is_checkmate()
    })
}

/// What each move of an analysed game does, and after each inaccuracy, mistake, miss or blunder
/// what the engine's best move instead and the other side's best reply to the move played would
/// do (the review's best move and the first move of the stored line after the move).
pub fn review_ideas(initial_fen: Option<&str>, uci: &[String], review: &crate::review::Review, lines: &[Vec<crate::review::Line>]) -> Vec<GameIdeas> {
    let others: Vec<(usize, Option<String>, Option<String>)> = review
        .moves
        .iter()
        .filter(|m| m.class.is_problem())
        .map(|m| {
            let ply = m.ply as usize;
            let reply = lines.get(ply).and_then(|l| l.first()).and_then(|l| l.pv.first()).cloned();
            (ply, m.best_uci.clone(), reply)
        })
        .collect();
    game_ideas(initial_fen, uci, &others)
}

/// What each move of a game does (standard chess from `initial_fen` or the start), and for the
/// plies in `others` what the best move instead (`best`, UCI) and the other side's best reply
/// (`reply`, UCI) would do. A move that does not fit stops the game there.
pub fn game_ideas(initial_fen: Option<&str>, uci: &[String], others: &[(usize, Option<String>, Option<String>)]) -> Vec<GameIdeas> {
    let start = match initial_fen {
        Some(fen) => match fen.parse::<Fen>().ok().and_then(|f| f.into_position::<Chess>(CastlingMode::Standard).ok()) {
            Some(p) => p,
            None => return Vec::new(),
        },
        None => Chess::default(),
    };
    let mut positions = vec![start];
    let mut moves: Vec<Move> = Vec::new();
    for u in uci {
        let pos = positions.last().expect("a position");
        let Some(m) = u.parse::<UciMove>().ok().and_then(|m| m.to_move(pos).ok()) else { break };
        let mut next = pos.clone();
        next.play_unchecked(m);
        moves.push(m);
        positions.push(next);
    }
    let parse = |pos: &Chess, u: &Option<String>| u.as_ref().and_then(|u| u.parse::<UciMove>().ok()).and_then(|m| m.to_move(pos).ok());
    (0..moves.len())
        .map(|i| {
            let earlier = i.checked_sub(1).map(|k| &positions[k]);
            let prev = i.checked_sub(1).map(|k| moves[k]);
            let other = others.iter().find(|o| o.0 == i + 1);
            let best = other.and_then(|o| parse(&positions[i], &o.1)).map(|m| does_of(earlier, prev, &positions[i], m));
            let reply = other.and_then(|o| parse(&positions[i + 1], &o.2)).map(|m| does_of(Some(&positions[i]), Some(moves[i]), &positions[i + 1], m));
            GameIdeas { ply: i + 1, played: Some(does_of(earlier, prev, &positions[i], moves[i])), best, reply }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use shakmaty::san::San;

    /// UCI moves from SAN ("e4 e5 Nf3 …").
    fn uci(san: &str) -> Vec<String> {
        let mut pos = Chess::default();
        san.split_whitespace()
            .map(|s| {
                let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
                pos.play_unchecked(m);
                m.to_uci(shakmaty::CastlingMode::Standard).to_string()
            })
            .collect()
    }

    fn main_of(line: &str, ply: usize) -> Option<Idea> {
        line_ideas(&uci(line)).unwrap()[ply - 1].main.clone()
    }

    const ITALIAN: &str = "e4 e5 Nf3 Nc6 Bc4 Bc5 c3 Nf6 d3 d6 O-O O-O Re1 a6 Bb3 Ba7 h3";
    const CARO: &str = "e4 c6 d4 d5 Nc3 dxe4 Nxe4 Bf5 Ng3 Bg6 h4 h6 Nf3 Nd7 h5 Bh7 Bd3 Bxd3 Qxd3 e6";
    const KID: &str = "d4 Nf6 c4 g6 Nc3 Bg7 e4 d6 Nf3 O-O Be2 e5 O-O Nc6 d5 Ne7";
    const KIA: &str = "Nf3 Nf6 g3 d5 Bg2 e6 O-O Be7 d3 O-O Nbd2 c5 e4 Nc6 Re1";

    #[test]
    fn the_italian_reads_well() {
        let ideas = line_ideas(&uci(ITALIAN)).unwrap();
        assert!(matches!(ideas[2].main, Some(Idea::AttacksPawn { ref target }) if target.square == "e5"));
        assert!(matches!(ideas[3].main, Some(Idea::Defends { ref target }) if target.square == "e5"));
        assert!(matches!(ideas[4].main, Some(Idea::AimsAt { ref square, again: false }) if square == "f7"));
        assert_eq!(ideas[4].arrow, Some(["c4".into(), "f7".into()]));
        assert!(matches!(ideas[6].main, Some(Idea::Prepares { ref push }) if push == "d4"), "4.c3 prepares d4");
        assert!(matches!(ideas[10].main, Some(Idea::Castles { long: false, again: false })));
        assert!(matches!(ideas[11].main, Some(Idea::Castles { long: false, again: true })));
        assert!(matches!(ideas[13].main, Some(Idea::MakesRoom { ref square, piece: "bishop" }) if square == "a7"));
        match &ideas[14].main {
            Some(Idea::StepsBackEarly { threats, aims }) => {
                assert!(threats.contains(&"…Na5".to_string()) && threats.contains(&"…d5".to_string()), "{threats:?}");
                assert_eq!(aims.as_deref(), Some("f7"));
            }
            other => panic!("8.Bb3: {other:?}"),
        }
        assert!(matches!(ideas[16].main, Some(Idea::KeepsOff { ref square, .. }) if square == "g4"));
    }

    #[test]
    fn the_kings_indian_lines_name_the_fianchetto_the_closed_centre_and_the_plan() {
        let kid = line_ideas(&uci(KID)).unwrap();
        assert!(matches!(kid[3].main, Some(Idea::PreparesFianchetto { ref square }) if square == "g7"));
        assert!(matches!(kid[5].main, Some(Idea::Fianchetto { ref square }) if square == "g7"));
        assert!(matches!(kid[6].main, Some(Idea::BroadCentre)));
        assert!(matches!(kid[7].main, Some(Idea::Prepares { ref push }) if push == "e5"));
        // 6…e5 is defended by d6: no gambit.
        assert!(!kid[11].all.iter().any(|x| matches!(x, Idea::Gambit { .. })));
        assert!(matches!(kid[14].main, Some(Idea::AttacksPiece { .. })));
        assert!(matches!(kid[14].second, Some(Idea::ClosesCentre { mine: "queenside", theirs: "kingside" })), "8.d5: {:?}", kid[14].second);
        assert!(matches!(kid[15].main, Some(Idea::SupportsBreak { ref push, wing: "kingside" }) if push == "f5"), "8…Ne7: {:?}", kid[15].main);
        let kia = line_ideas(&uci(KIA)).unwrap();
        assert!(matches!(kia[2].main, Some(Idea::PreparesFianchetto { .. })));
        assert!(matches!(kia[4].main, Some(Idea::Fianchetto { ref square }) if square == "g2"));
        assert!(matches!(kia[8].main, Some(Idea::Prepares { ref push }) if push == "e4"));
        assert!(matches!(kia[10].main, Some(Idea::Prepares { ref push }) if push == "e4"), "6.Nbd2: {:?}", kia[10].main);
    }

    #[test]
    fn the_caro_kann_reads_as_before() {
        let ideas = line_ideas(&uci(CARO)).unwrap();
        assert!(matches!(ideas[1].main, Some(Idea::Prepares { ref push }) if push == "d5"));
        assert!(matches!(ideas[3].main, Some(Idea::Challenges { ref target }) if target.square == "e4"));
        assert!(matches!(ideas[4].main, Some(Idea::Defends { ref target }) if target.square == "e4"), "3.Nc3 defends e4 first");
        assert!(matches!(ideas[10].main, Some(Idea::PreparesPushAgainst { ref push, .. }) if push == "h5"));
        assert!(matches!(ideas[11].main, Some(Idea::MakesRoom { ref square, .. }) if square == "h7"));
        assert!(matches!(ideas[16].main, Some(Idea::OffersTrade { piece: "bishop" })));
        // 4…Bf5 comes out from home: no step back.
        assert!(matches!(ideas[7].main, Some(Idea::AttacksPiece { ref target }) if target.square == "e4"), "{:?}", ideas[7].main);
        // 7…Nd7: two attackers on e5, one defender: no "prepares e5".
        assert!(!ideas[13].all.iter().any(|x| matches!(x, Idea::Prepares { .. })));
    }

    #[test]
    fn the_same_position_gets_the_same_facts_whatever_follows() {
        // 2.c4 in the Queen's Gambit Declined and Accepted.
        let declined = line_ideas(&uci("d4 d5 c4 e6")).unwrap();
        let accepted = line_ideas(&uci("d4 d5 c4 dxc4")).unwrap();
        assert_eq!(declined[2], accepted[2]);
        assert!(matches!(declined[2].main, Some(Idea::Challenges { .. })));
        assert!(matches!(declined[2].second, Some(Idea::Gambit { .. })));
    }

    #[test]
    fn rules_that_went_wrong_stay_right() {
        // 3.Bb5: h3 lies on the other diagonal, not on the bishop's path.
        let ruy = line_ideas(&uci("e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Be7 Re1 b5 Bb3 d6 c3 O-O h3")).unwrap();
        assert!(!ruy[4].all.iter().any(|x| matches!(x, Idea::OutBefore { pawn_move } if pawn_move == "h3")));
        // 1.e4 prepares nothing against a knight that is not there yet.
        let alekhine = line_ideas(&uci("e4 Nf6 e5 Nd5")).unwrap();
        assert!(!alekhine[0].all.iter().any(|x| matches!(x, Idea::PreparesPushAgainst { .. })));
        // The pins of the Nimzo and the Queen's Gambit.
        assert!(matches!(main_of("d4 Nf6 c4 e6 Nc3 Bb4", 6), Some(Idea::Pins { ref piece, to: "king" }) if piece.square == "c3"));
        assert!(matches!(main_of("d4 d5 c4 e6 Nc3 Nf6 Bg5", 7), Some(Idea::Pins { ref piece, to: "queen" }) if piece.square == "f6"));
        // A gambit, marked for a reader.
        let kg = line_ideas(&uci("e4 e5 f4 exf4")).unwrap();
        assert!(matches!(kg[2].second, Some(Idea::Gambit { .. })));
        assert!(kg[2].doubts.contains(&Doubt::Sacrifice));
        // 3.e4 in the Trompowsky is no gambit: the knight on f6 is pinned to the queen.
        let tromp = line_ideas(&uci("d4 Nf6 Bg5 e6 e4")).unwrap();
        assert!(!tromp[4].all.iter().any(|x| matches!(x, Idea::Gambit { .. })), "{:?}", tromp[4].all);
        // The Latvian leaves e5 to be taken (2.Nf3 attacked it); the Queen's Gambit's 3.Nf3 does
        // not "leave" c4, which was offered on move 2.
        let latvian = line_ideas(&uci("e4 e5 Nf3 f5")).unwrap();
        assert!(latvian[3].all.iter().any(|x| matches!(x, Idea::LeavesEnPrise { target } if target.square == "e5")));
        let qg = line_ideas(&uci("d4 d5 c4 e6 Nf3")).unwrap();
        assert!(!qg[4].all.iter().any(|x| matches!(x, Idea::LeavesEnPrise { .. })));
        // 3.Bb5 attacks the knight that alone defends e5; 3…Bb4+ develops with check.
        assert!(matches!(main_of("e4 e5 Nf3 Nc6 Bb5", 5), Some(Idea::AttacksDefender { ref target, ref defended }) if target.square == "c6" && defended.square == "e5"));
        assert_eq!(main_of("d4 Nf6 c4 e6 Nf3 Bb4+", 6), Some(Idea::GivesCheck));
    }

    #[test]
    fn a_blocked_check_a_broad_centre_and_castling_as_well() {
        assert_eq!(main_of("d4 Nf6 c4 e6 Nf3 b6 g3 Ba6 b3 Bb4+ Bd2", 11), Some(Idea::BlocksCheck));
        assert!(matches!(main_of("e4 Nc6 d4 d5 e5", 5), Some(Idea::TakesCentre { .. })));
        assert_eq!(main_of("e4 e6 d4", 3), Some(Idea::BroadCentre));
        let ideas = line_ideas(&uci("e4 e5 d4 exd4 Qxd4 Nc6 Qe3 Nf6 Nc3 Bb4 Bd2 O-O O-O-O")).unwrap();
        assert!(matches!(ideas[12].main, Some(Idea::Castles { long: true, again: false })));
        assert!(matches!(main_of("d4 Nf6 c4 e5 dxe5 Ng4 Bf4 Nc6 Nf3", 9), Some(Idea::Defends { ref target }) if target.square == "e5"));
    }

    #[test]
    fn every_fixed_sentence_is_said_in_a_library_lesson_for_the_right_side() {
        let mut found = HashSet::new();
        for card in crate::library::library() {
            let white = crate::library::opening(&card.id).expect("opening").main.side == crate::library::Side::White;
            let line = crate::library::lesson_line(&card.id).expect("lesson line");
            for m in line_ideas(&line).expect("legal") {
                let Some(key) = m.fixed else { continue };
                assert!(m.main.is_none() && m.second.is_none() && m.develops.is_none(), "{} {}", card.id, m.san);
                let (_, yours) = fixed()[&(m.before.clone(), m.uci.clone())];
                assert_eq!(yours, (m.color == "white") == white, "{key} in {}: whose move", card.id);
                found.insert(key);
            }
        }
        for (key, _) in fixed().values() {
            assert!(found.contains(key), "lesson-fixed.tsv: {key} is in no lesson");
        }
        assert_eq!(found.len(), fixed().len(), "a key is used twice");
    }

    #[test]
    fn develops_alone_is_said_twice_a_side_at_most() {
        let ideas = line_ideas(&uci("Nf3 Nf6 Nc3 Nc6 Nb1 Nb8 Nc3 Nc6")).unwrap();
        let white: Vec<_> = ideas.iter().filter(|m| m.color == "white" && m.main.is_none()).map(|m| m.develops.is_some()).collect();
        assert!(white.iter().filter(|&&d| d).count() <= DEVELOPS_ALONE);
    }

    #[test]
    fn a_king_move_and_a_check_are_marked() {
        let ideas = line_ideas(&uci("e4 f5 exf5 Kf7 Qh5+")).unwrap();
        assert!(ideas[3].doubts.contains(&Doubt::KingMove));
        assert!(ideas[4].doubts.contains(&Doubt::Check));
    }

    #[test]
    fn a_game_says_what_each_move_does_and_what_the_other_moves_would_do() {
        let moves = uci("e4 e5 Bc4 Nc6 Qh5 Nf6");
        let ideas = game_ideas(None, &moves, &[(6, Some("d8e7".into()), Some("h5f7".into()))]);
        assert_eq!(ideas.len(), 6);
        assert_eq!(ideas[2].played.as_ref().unwrap().develops, Some("bishop"));
        assert!(ideas[4].played.as_ref().unwrap().threatens_mate, "Qh5 threatens Qxf7#");
        assert!(!ideas[3].played.as_ref().unwrap().threatens_mate);
        let sixth = &ideas[5];
        assert!(sixth.best.as_ref().unwrap().ideas.iter().any(|i| matches!(i, Idea::Defends { .. })), "{:?}", sixth.best);
        assert!(sixth.reply.as_ref().unwrap().ideas.iter().any(|i| matches!(i, Idea::Takes { .. })), "{:?}", sixth.reply);
        assert!(ideas[0].best.is_none() && ideas[0].reply.is_none());
        // A move that does not fit ends the game there.
        assert_eq!(game_ideas(None, &["e2e4".into(), "e2e4".into()], &[]).len(), 1);
    }
}
