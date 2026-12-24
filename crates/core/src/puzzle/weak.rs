//! Your weak motifs: the puzzle themes behind the mistakes, misses and
//! blunders of your own games, read from the facts of the move explanations. The Puzzles screen offers the most
//! frequent ones as theme filters.
//!
//! Each theme is counted two ways, because they need different training:
//! **allowed** (after your move the opponent uses it: you lost material to a fork) and
//! **missed** (the better move had it: you missed a fork). A move counts each theme once per
//! way. Facts without a motif (material lost to a plain capture sequence, the evaluation)
//! count nothing.

use std::collections::BTreeMap;

use crate::{
    explain::{Fact, MoveFacts},
    game::Side,
    review::{MoveClass, Review},
};

/// The classes of your moves that count.
pub const COUNTED: [MoveClass; 3] = [MoveClass::Mistake, MoveClass::Miss, MoveClass::Blunder];

/// How often a theme came up behind your mistakes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// You allowed it: the opponent's motif after your move.
    pub allowed: u32,
    /// You missed it: the better move's motif.
    pub missed: u32,
}

impl Count {
    pub fn total(self) -> u32 {
        self.allowed + self.missed
    }
}

/// The puzzle theme a fact stands for (the Lichess theme ids), and whether you allowed it
/// (`false`) or missed it (`true`).
pub fn theme_of(fact: &Fact) -> Option<(&'static str, bool)> {
    let mate = |back_rank: bool| if back_rank { "backRankMate" } else { "mate" };
    match fact {
        Fact::AllowsMate { back_rank, .. } => Some((mate(*back_rank), false)),
        Fact::MissedMate { back_rank, .. } => Some((mate(*back_rank), true)),
        Fact::AllowsPromotion { .. } => Some(("promotion", false)),
        Fact::MissedPromotion { .. } => Some(("promotion", true)),
        Fact::LosesMaterial { motif, .. } => motif.as_ref().map(|m| (m.id(), false)),
        Fact::MissedMaterial { motif, .. } => motif.as_ref().map(|m| (m.id(), true)),
        _ => None,
    }
}

/// Adds the themes of one game's facts to `counts`: only `user`'s moves of a counted class.
pub fn add_game(counts: &mut BTreeMap<&'static str, Count>, review: &Review, facts: &[MoveFacts], user: Side) {
    for f in facts {
        let Some(m) = f.ply.checked_sub(1).and_then(|i| review.moves.get(i as usize)) else { continue };
        if m.color != user || !COUNTED.contains(&m.class) {
            continue;
        }
        let mut seen: Vec<(&'static str, bool)> = f.facts.iter().filter_map(theme_of).collect();
        seen.sort_unstable();
        seen.dedup();
        for (theme, missed) in seen {
            let c = counts.entry(theme).or_default();
            if missed {
                c.missed += 1;
            } else {
                c.allowed += 1;
            }
        }
    }
}

/// The themes by how often they came up in all (allowed and missed), most first (ties by id),
/// those seen at least `min` times.
pub fn ranked(counts: &BTreeMap<&'static str, Count>, min: u32) -> Vec<(&'static str, Count)> {
    let mut v: Vec<_> = counts.iter().filter(|&(_, c)| c.total() >= min).map(|(&t, &c)| (t, c)).collect();
    v.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then(a.0.cmp(b.0)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        explain::{LineRef, PieceAt, motifs::Motif},
        review::{MoveReview, Phase},
        uci::Score,
    };

    fn piece(p: &'static str, square: &str, color: &'static str) -> PieceAt {
        PieceAt { piece: p, square: square.into(), color }
    }

    fn line() -> LineRef {
        LineRef { from_ply: 1, san: vec![], uci: vec![], key: 0, motif: None }
    }

    fn mv(ply: u32, color: Side, class: MoveClass) -> MoveReview {
        MoveReview {
            ply,
            color,
            best_uci: None,
            ep_before: 0.5,
            ep_after: 0.3,
            ep_loss: 0.2,
            class,
            is_only_move: false,
            is_key_moment: false,
            accuracy: 50.0,
            phase: Phase::Middlegame,
            contradicted: false,
        }
    }

    fn fork_motif() -> Motif {
        Motif::Fork { by: piece("knight", "c7", "black"), targets: vec![], check: true }
    }

    fn fork() -> Fact {
        Fact::LosesMaterial {
            amount: 5,
            trade: None,
            piece: piece("rook", "a8", "white"),
            motif: Some(fork_motif()),
            already: false,
            line: line(),
        }
    }

    #[test]
    fn counts_the_motifs_of_your_mistakes_once_per_move_allowed_and_missed() {
        let review = Review {
            moves: vec![
                mv(1, Side::White, MoveClass::Blunder),
                mv(2, Side::Black, MoveClass::Blunder),
                mv(3, Side::White, MoveClass::Inaccuracy),
                mv(4, Side::Black, MoveClass::Good),
                mv(5, Side::White, MoveClass::Miss),
                mv(6, Side::Black, MoveClass::Best),
                mv(7, Side::White, MoveClass::Mistake),
            ],
            players: vec![],
            middlegame_ply: None,
            endgame_ply: None,
        };
        let missed_mate = Fact::MissedMate { moves: 2, back_rank: true, line: None };
        let facts = vec![
            // Your blunder: lost to a fork, and the same fork told twice counts once.
            MoveFacts { ply: 1, facts: vec![fork(), fork()] },
            // The opponent's blunder: not yours.
            MoveFacts { ply: 2, facts: vec![fork()] },
            // An inaccuracy: not counted.
            MoveFacts { ply: 3, facts: vec![fork()] },
            // A miss: the mate and a fork you missed.
            MoveFacts { ply: 5, facts: vec![missed_mate, Fact::MissedMaterial { amount: 5, trade: None, piece: piece("rook", "a8", "black"), motif: Some(fork_motif()), line: line() }] },
            // Only the evaluation: nothing.
            MoveFacts { ply: 7, facts: vec![Fact::EvalSwing { best: Score::Cp(100), played: Score::Cp(-100) }] },
        ];
        let mut counts = BTreeMap::new();
        add_game(&mut counts, &review, &facts, Side::White);
        add_game(&mut counts, &review, &facts[..1], Side::White);
        let c = |allowed, missed| Count { allowed, missed };
        assert_eq!(ranked(&counts, 1), [("fork", c(2, 1)), ("backRankMate", c(0, 1))]);
        assert_eq!(ranked(&counts, 2), [("fork", c(2, 1))]);
    }
}
