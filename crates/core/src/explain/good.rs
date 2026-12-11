//! Why a good move works (Brilliant, Great): what the sacrifice gives up and what it gets in
//! return, what the move wins or forces, and for the only good move what goes wrong after the
//! next best one. Same rules as for mistakes: only what the engine's line and the board prove.

use shakmaty::{Color, Move, Position, Role};

use super::{Fact, Input, LineRef, PieceAt, Walk, balance, explain, motifs, negate, parse, piece_at, value};
use crate::{
    review::{Line, MoveClass},
    uci::Score,
};

/// Half-moves after the move within which the opponent takes the piece given up.
const SACRIFICE_WITHIN: usize = 3;

pub(super) fn explain_good(input: &Input<'_>) -> Vec<Fact> {
    let Some(played) = parse(input.before, input.played) else { return Vec::new() };
    let mut after = input.before.clone();
    after.play_unchecked(played);
    if after.is_checkmate() {
        let walk = Walk::new(input.before, &[input.played.to_string()], input.ply);
        return vec![Fact::Mates { moves: 1, back_rank: walk.back_rank_mate(), line: walk.mate_line(1) }];
    }
    let Some(reply) = input.lines_after.first() else { return Vec::new() };
    let mover = input.before.turn();
    let white = |s: Score| if mover == Color::White { s } else { negate(s) };

    // The line of the move: the best line before it when that starts with the move (the same
    // line that explains the opponent's mistake before it), else the move and the reply line.
    let best = input.lines_before.first().filter(|l| l.pv.first().and_then(|u| parse(input.before, u)) == Some(played));
    let (pv, mate): (Vec<String>, Option<u32>) = match best {
        Some(l) => (
            l.pv.clone(),
            match l.score {
                Score::Mate(n) if n > 0 => Some(n as u32),
                _ => None,
            },
        ),
        None => (
            std::iter::once(input.played.to_string()).chain(reply.pv.iter().cloned()).collect(),
            match reply.score {
                Score::Mate(n) if n < 0 => Some(n.unsigned_abs() + 1),
                _ => None,
            },
        ),
    };
    let walk = Walk::new(input.before, &pv, input.ply);
    let after_score = best.map_or(negate(reply.score), |l| l.score);

    // Taking back what the opponent just took: that is the whole point of the move.
    let recapture = played.is_capture() && input.previous.is_some_and(|p| p.is_capture() && p.to() == played.to());
    if recapture && input.class == MoveClass::Great {
        return piece_at(input.before, played.to()).map(|piece| vec![Fact::TakesBack { piece, line: walk.line_ref(0, None) }]).unwrap_or_default();
    }

    // A Brilliant move gives something up. A Great one counts as a sacrifice when the reply
    // takes the piece, the line ends with the mover behind in material (a piece given and won
    // back is a trade), and the engine still rates the mover clearly better: given for the
    // attack or the initiative, not to hold a worse position.
    let start = balance(input.before, mover);
    let sacrifice = match input.class {
        MoveClass::Brilliant => sacrifice(&walk, mover, start, SACRIFICE_WITHIN),
        MoveClass::Great if walk.settled(mover) < start && ahead(after_score) => sacrifice(&walk, mover, start, 1),
        _ => None,
    };

    // What the move gets: mate, a draw, a promotion, material.
    let payoff = if let Some(n) = mate {
        Some(Fact::Mates { moves: n, back_rank: walk.back_rank_mate(), line: walk.mate_line(n) })
    } else if let Some(how) = draw(&walk).filter(|_| matches!(after_score, Score::Cp(c) if c.abs() <= 50)) {
        Some(Fact::Draws { how, line: walk.line_ref(walk.moves.len() - 1, None) })
    } else if let Some(i) = motifs::promotion(&walk, mover) {
        let square = walk.moves[i].from().map_or(walk.moves[i].to(), |from| walk.origin(i, from, 1));
        Some(Fact::Promotes { pawn: PieceAt::new(Role::Pawn, mover, square), square: walk.moves[i].to().to_string(), line: walk.line_ref(i, None) })
    } else {
        let (change, trade) = walk.gain(mover);
        motifs::win(&walk, mover, &[], Some(change)).filter(|_| change >= 1).map(|w| Fact::WinsMaterial {
            amount: change,
            trade,
            piece: w.piece,
            motif: w.motif,
            // Behind before, about even after: what the opponent took comes back.
            back: start <= -1 && start + change <= 1,
            line: walk.line_ref(w.capture, w.motif_at),
        })
    };

    let only = (input.class == MoveClass::Great).then(|| only_move(input, played)).flatten();
    // A Great move whose next best one is far worse: a pawn won does not explain that, so the
    // only-move fact does (same 40 % share as for mistakes).
    let payoff = match (&payoff, &only) {
        (Some(Fact::WinsMaterial { amount, .. }), Some(Fact::OnlyMove { best: Score::Cp(b), second: Score::Cp(s), .. }))
            if input.class == MoveClass::Great && amount * 100 * 10 < (b - s).abs() * 4 =>
        {
            None
        }
        _ => payoff,
    };

    let mut facts: Vec<Fact> = match input.class {
        // Nothing concrete in return: the evaluation tells what the sacrifice is for.
        _ if sacrifice.is_some() && payoff.is_none() => sacrifice.into_iter().collect(),
        _ if sacrifice.is_some() => [sacrifice, payoff].into_iter().flatten().collect(),
        MoveClass::Brilliant => [payoff, only].into_iter().flatten().collect(),
        // What the move gets is the point; "the only move" adds to it when the next best one
        // fails in a way the line proves.
        _ if payoff.is_some() => [payoff, only.filter(|f| matches!(f, Fact::OnlyMove { reason: Some(_), .. }))].into_iter().flatten().collect(),
        _ => only.into_iter().collect(),
    };
    facts.truncate(2);
    if facts.is_empty() || (facts.len() == 1 && matches!(facts[0], Fact::Sacrifice { .. })) {
        // Nothing concrete in return: the evaluation after the move tells it.
        let best = input.lines_before.first().map_or(after_score, |l| l.score);
        facts.push(Fact::EvalSwing { best: white(best), played: white(after_score) });
    }
    facts
}

/// The mover stands clearly better (a pawn or more, or mates).
fn ahead(score: Score) -> bool {
    match score {
        Score::Cp(c) => c >= 100,
        Score::Mate(n) => n > 0,
    }
}

/// The piece given up: the first capture of one of the mover's pieces within `within`
/// half-moves after the move that leaves the mover behind in material. Named where it stands
/// after the move.
fn sacrifice(walk: &Walk, mover: Color, start: i32, within: usize) -> Option<Fact> {
    (1..=within.min(walk.moves.len().saturating_sub(1))).filter(|&i| walk.positions[i].turn() != mover).find_map(|i| {
        let m = walk.moves[i];
        m.capture()?;
        if balance(walk.after(i), mover) >= start {
            return None;
        }
        let role = walk.positions[i].board().role_at(m.to())?;
        Some(Fact::Sacrifice { piece: PieceAt::new(role, mover, walk.origin(i, m.to(), 1)), line: walk.line_ref(i, None) })
    })
}

/// How the line ends in a draw, if it does before running out.
fn draw(walk: &Walk) -> Option<&'static str> {
    if walk.moves.is_empty() || walk.moves.len() >= super::LOOKAHEAD {
        return None;
    }
    if walk.end.is_stalemate() {
        Some("stalemate")
    } else if walk.end.is_insufficient_material() {
        Some("material")
    } else {
        None
    }
}

/// The next best move and what goes wrong after it.
fn only_move(input: &Input<'_>, played: Move) -> Option<Fact> {
    let best = input.lines_before.first()?;
    let alt = input.lines_before.iter().find(|l| l.pv.first().and_then(|u| parse(input.before, u)) != Some(played))?;
    let alt_move = alt.pv.first()?;
    let alt_walk = Walk::new(input.before, &alt.pv, input.ply);
    if alt_walk.moves.is_empty() {
        return None;
    }
    // Explain the next best move as if it had been played, against the move that was.
    let rest = Line { score: negate(alt.score), pv: alt.pv[1..].to_vec(), depth: alt.depth };
    let reason = explain(&Input {
        before: input.before,
        ply: input.ply,
        played: alt_move,
        previous: input.previous,
        class: MoveClass::Mistake,
        lines_before: std::slice::from_ref(best),
        lines_after: std::slice::from_ref(&rest),
    })
    .into_iter()
    .find(|f| matches!(f, Fact::AllowsMate { .. } | Fact::AllowsPromotion { .. } | Fact::LosesMaterial { .. }))
    .and_then(|f| with_first(f, &alt_walk, input.before.turn()));
    let line = match &reason {
        Some(Fact::AllowsMate { line: Some(line), .. } | Fact::AllowsPromotion { line, .. } | Fact::LosesMaterial { line, .. }) => line.clone(),
        _ => alt_walk.line_ref(0, None),
    };
    let white = |s: Score| if input.before.turn() == Color::White { s } else { negate(s) };
    Some(Fact::OnlyMove { line, reason: reason.map(Box::new), best: white(best.score), second: white(alt.score) })
}

/// The fact with the next best move put in front of its line (the line then starts at that
/// move, instead of after it); material is then counted from before that move as well.
fn with_first(fact: Fact, alt: &Walk, mover: Color) -> Option<Fact> {
    let (san, uci) = (&alt.san[0], &alt.uci[0]);
    let shift = |mut l: LineRef| {
        l.from_ply -= 1;
        l.san.insert(0, san.to_string());
        l.uci.insert(0, uci.to_string());
        l.key += 1;
        l.motif = l.motif.map(|m| m + 1);
        l
    };
    Some(match fact {
        Fact::AllowsMate { moves, back_rank, line } => Fact::AllowsMate { moves, back_rank, line: line.map(shift) },
        Fact::AllowsPromotion { pawn, square, line } => Fact::AllowsPromotion { pawn, square, line: shift(line) },
        Fact::LosesMaterial { mut amount, mut trade, piece, motif, already, line } => {
            // What the next best move takes itself counts against what is lost after it; if
            // that evens it out, nothing is lost on balance.
            if let Some(role) = alt.moves[0].capture() {
                let v = value(role);
                amount -= v;
                if amount < 1 {
                    return None;
                }
                if let Some(t) = trade.as_mut() {
                    match t.won.iter().position(|p| super::value_of(p) == v) {
                        Some(i) => {
                            t.won.remove(i);
                        }
                        None => t.gave.push(PieceAt::new(role, !mover, alt.moves[0].to())),
                    }
                }
            }
            Fact::LosesMaterial { amount, trade, piece, motif, already, line: shift(line) }
        }
        other => other,
    })
}
