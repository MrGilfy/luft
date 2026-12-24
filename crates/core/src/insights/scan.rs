//! What Insights reads from one analyzed game beyond the stored numbers: the user's Mistakes,
//! Misses and Blunders with their motifs and positions, and the user's accuracy per phase over
//! open positions. Explaining a game takes a while, so the caller keeps the result per analysis.

use shakmaty::{EnPassantMode, Position, fen::Fen};

use super::{Mistake, MotifHit, OPEN_EP, PHASE_MOVES_MIN};
use crate::{
    explain::{explain_game, parse},
    game::Side,
    puzzle::weak::{COUNTED, theme_of},
    review::{Line, Phase, Review, phase_accuracy, play_line},
};

/// One analyzed game, seen from the user's side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scan {
    pub mistakes: Vec<Mistake>,
    /// Accuracy in the opening, middlegame and endgame over the user's moves in open positions
    /// (see [`OPEN_EP`]), with the review's own formula and weights; `None` for a phase with
    /// fewer than [`PHASE_MOVES_MIN`] such moves.
    pub phases: [Option<f64>; 3],
}

/// Reads one analyzed game. `moves`: the game's moves (UCI); `lines`: the stored engine lines.
pub fn scan(initial_fen: Option<&str>, chess960: bool, moves: &[String], review: &Review, lines: &[Vec<Line>], user: Side) -> Scan {
    let open = |ply: u32| {
        review.moves.get(ply as usize - 1).is_some_and(|m| m.color == user && m.ep_before > OPEN_EP.0 && m.ep_before < OPEN_EP.1)
    };
    let mut phases = phase_accuracy(initial_fen, chess960, moves, lines, review, user, open).unwrap_or([None; 3]);
    for (i, phase) in [Phase::Opening, Phase::Middlegame, Phase::Endgame].into_iter().enumerate() {
        if review.moves.iter().filter(|m| m.phase == phase && open(m.ply)).count() < PHASE_MOVES_MIN {
            phases[i] = None;
        }
    }
    Scan { mistakes: mistakes(initial_fen, chess960, moves, review, lines, user), phases }
}

fn fen(pos: &shakmaty::Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

/// The user's mistakes with their motifs (from the facts of the move explanations) and positions.
fn mistakes(initial_fen: Option<&str>, chess960: bool, moves: &[String], review: &Review, lines: &[Vec<Line>], user: Side) -> Vec<Mistake> {
    let facts = explain_game(initial_fen, chess960, moves, review, lines);
    let Some((mut pos, _)) = play_line(initial_fen, chess960, &[]) else { return Vec::new() };
    let mut out = Vec::new();
    let mut previous: Option<&String> = None;
    for (i, uci) in moves.iter().enumerate() {
        let ply = i as u32 + 1;
        let Some(m) = parse(&pos, uci) else { break };
        let mut next = pos.clone();
        next.play_unchecked(m);
        if let Some(r) = review.moves.get(i).filter(|r| r.color == user && COUNTED.contains(&r.class)) {
            let mut motifs: Vec<MotifHit> = Vec::new();
            for f in facts.iter().filter(|f| f.ply == ply).flat_map(|f| &f.facts) {
                let Some((theme, missed)) = theme_of(f) else { continue };
                if motifs.iter().any(|h| h.theme == theme && h.missed == missed) {
                    continue;
                }
                let arrow = fact_line(f).and_then(|l| l.uci.first().cloned());
                motifs.push(MotifHit { theme, missed, arrow });
            }
            out.push(Mistake {
                ply,
                class: r.class,
                before: fen(&pos),
                after: fen(&next),
                played: uci.clone(),
                previous: previous.cloned(),
                motifs,
            });
        }
        pos = next;
        previous = Some(uci);
    }
    out
}

/// The line of a fact that names a motif. An allowed motif's line starts with the opponent's
/// reply, a missed one's with the better move.
fn fact_line(f: &crate::explain::Fact) -> Option<&crate::explain::LineRef> {
    use crate::explain::Fact;
    match f {
        Fact::AllowsMate { line, .. } | Fact::MissedMate { line, .. } => line.as_ref(),
        Fact::AllowsPromotion { line, .. }
        | Fact::MissedPromotion { line, .. }
        | Fact::LosesMaterial { line, .. }
        | Fact::MissedMaterial { line, .. } => Some(line),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        review::{MoveClass, MoveReview},
        uci::Score,
    };

    fn line(score: Score, pv: &[&str]) -> Line {
        Line { score, pv: pv.iter().map(|s| s.to_string()).collect(), depth: 20 }
    }

    #[test]
    fn scan_finds_the_users_blunder_its_motif_and_both_positions() {
        // 1. e4 e5 2. Nf3 Nc6 3. Nd4?? (the knight walks into exd4).
        let moves: Vec<String> = ["e2e4", "e7e5", "g1f3", "b8c6", "f3d4"].iter().map(|s| s.to_string()).collect();
        let mv = |ply: u32, class: MoveClass| MoveReview {
            ply,
            color: if ply % 2 == 1 { Side::White } else { Side::Black },
            best_uci: None,
            ep_before: 0.5,
            ep_after: 0.5,
            ep_loss: 0.0,
            class,
            is_only_move: false,
            is_key_moment: false,
            accuracy: 100.0,
            phase: Phase::Opening,
            contradicted: false,
        };
        let review = Review {
            moves: vec![mv(1, MoveClass::Best), mv(2, MoveClass::Best), mv(3, MoveClass::Best), mv(4, MoveClass::Best), mv(5, MoveClass::Blunder)],
            players: vec![],
            middlegame_ply: None,
            endgame_ply: None,
        };
        let mut lines: Vec<Vec<Line>> = (0..6).map(|i| vec![line(Score::Cp(if i % 2 == 0 { 30 } else { -30 }), &[])]).collect();
        lines[4] = vec![line(Score::Cp(40), &["f1b5", "a7a6"])];
        lines[5] = vec![line(Score::Cp(250), &["e5d4", "c2c3"])];

        let found = scan(None, false, &moves, &review, &lines, Side::White);
        let [m] = &found.mistakes[..] else { panic!("{found:?}") };
        assert_eq!((m.ply, m.class, m.played.as_str(), m.previous.as_deref()), (5, MoveClass::Blunder, "f3d4", Some("b8c6")));
        assert_eq!(m.before, "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3");
        assert_eq!(m.after, "r1bqkbnr/pppp1ppp/2n5/4p3/3NP3/8/PPPP1PPP/RNBQKB1R b KQkq - 3 3");
        assert_eq!(m.motifs, [MotifHit { theme: "hangingPiece", missed: false, arrow: Some("e5d4".into()) }]);
        assert!(scan(None, false, &moves, &review, &lines, Side::Black).mistakes.is_empty(), "not Black's move");
        // All moves at 0.5 expected points are open, but three opening moves of White are needed.
        assert!(found.phases[0].is_some());
        assert_eq!(found.phases[1..], [None, None]);
    }

}
