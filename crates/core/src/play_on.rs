//! Playing on from a mistake in the review of a finished game: your better move is on the board,
//! you play a few moves on against Stockfish. This judges a move of yours the way the review
//! rates a game's moves (same model, same limits) and finds what is wrong with it.
//!
//! A move is taken back only from a Mistake on; an Inaccuracy goes on. Why a move is taken back is
//! told by facts about that move alone: what the better move would have done is left out, it would
//! give the solution away.

use serde::Serialize;
use shakmaty::{EnPassantMode, Position, fen::Fen, zobrist::Zobrist64};

use crate::{
    explain::{self, Fact, idea::{self, GameIdeas}},
    review::{self, ExpectedPoints, GameInput, Line, MoveClass, Special, Thresholds},
};

/// The position you move in: the game up to there and the moves played on.
pub struct Place<'a> {
    pub initial_fen: Option<&'a str>,
    pub chess960: bool,
    pub moves: &'a [String],
    /// Your rating in the game, for the expected points.
    pub rating: Option<i32>,
}

/// A move of yours, judged.
#[derive(Clone, Debug, Serialize)]
pub struct Judged {
    pub class: MoveClass,
    pub taken_back: bool,
    /// Expected points it gives away.
    pub loss: f64,
    /// Your expected points after it.
    pub ep: f64,
    /// What is wrong with a move taken back, the main point first: facts about the move itself, or
    /// the bare change of the evaluation when none is proven.
    pub facts: Vec<Fact>,
    /// What the move and the best reply to it do (a move taken back only).
    pub ideas: Option<GameIdeas>,
    /// Stockfish's line against it (a move taken back only).
    pub line: Vec<String>,
}

/// Judges `uci`. `before`: Stockfish's lines where you move; `after`: its lines after your move, from
/// the other side's view (none when the game is over there).
pub fn judge(place: &Place<'_>, uci: &str, before: &[Line], after: &[Line], model: &dyn ExpectedPoints, limits: &Thresholds) -> Result<Judged, String> {
    let (pos, _) = review::play_line(place.initial_fen, place.chess960, place.moves).ok_or("not a legal line")?;
    let fen = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
    let played = [uci.to_owned()];
    let rated = review::review(
        &GameInput {
            initial_fen: Some(&fen),
            chess960: place.chess960,
            moves: &played,
            lines: &[before.to_vec(), after.to_vec()],
            ratings: [place.rating; 2],
            user: None,
        },
        model,
        limits,
        &Special::default(),
    )
    .map_err(|e| e.to_string())?;
    let r = rated.moves.first().ok_or("no move")?;
    let taken_back = matches!(r.class, MoveClass::Mistake | MoveClass::Blunder);
    let mut out = Judged { class: r.class, taken_back, loss: r.ep_loss, ep: r.ep_after, facts: Vec::new(), ideas: None, line: Vec::new() };
    if !taken_back {
        return Ok(out);
    }
    let previous = place.moves.split_last().and_then(|(last, rest)| {
        let (p, _) = review::play_line(place.initial_fen, place.chess960, rest)?;
        last.parse::<shakmaty::uci::UciMove>().ok()?.to_move(&p).ok()
    });
    let facts = explain::explain(&explain::Input {
        before: &pos,
        ply: place.moves.len() as u32 + 1,
        played: uci,
        previous,
        class: r.class,
        lines_before: before,
        lines_after: after,
    });
    out.facts = about_the_move(facts);
    out.line = after.first().map(|l| l.pv.clone()).unwrap_or_default();
    if !place.chess960 {
        let mut all = place.moves.to_vec();
        all.push(uci.to_owned());
        let reply = after.first().and_then(|l| l.pv.first()).cloned();
        out.ideas = idea::game_ideas(place.initial_fen, &all, &[(all.len(), None, reply)]).pop().filter(|i| i.ply == all.len());
    }
    Ok(out)
}

/// The facts that say what the move itself gets wrong; what was missed names the better move.
fn about_the_move(facts: Vec<Fact>) -> Vec<Fact> {
    let own: Vec<Fact> = facts.iter().filter(|f| matches!(f, Fact::AllowsMate { .. } | Fact::AllowsPromotion { .. } | Fact::LosesMaterial { .. })).cloned().collect();
    if own.is_empty() { facts.into_iter().filter(|f| matches!(f, Fact::EvalSwing { .. })).collect() } else { own }
}

/// Why a game is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Draw {
    /// The side to move has no legal move and is not in check.
    Stalemate,
    /// The same position for the third time, the game's own moves included.
    Repetition,
    /// Neither side has enough left to mate.
    Material,
    /// 50 moves of each side without a capture or a pawn move.
    FiftyMoves,
}

/// The end of the game.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Over {
    /// Your points: 1, 0.5 or 0.
    pub points: f64,
    /// What makes it a draw.
    pub draw: Option<Draw>,
}

/// Whether the game is over after `moves` (`mover`: you moved last); `Ok(None)` while it goes on.
pub fn over(initial_fen: Option<&str>, chess960: bool, moves: &[String], mover: bool) -> Result<Option<Over>, String> {
    let mut seen: Vec<Zobrist64> = Vec::with_capacity(moves.len() + 1);
    let pos = review::play_through(initial_fen, chess960, moves, |p| seen.push(p.zobrist_hash(EnPassantMode::Legal))).ok_or("not a legal line")?;
    if pos.is_checkmate() {
        return Ok(Some(Over { points: if mover { 1.0 } else { 0.0 }, draw: None }));
    }
    let times = seen.last().map_or(0, |last| seen.iter().filter(|p| *p == last).count());
    let draw = if pos.is_stalemate() {
        Some(Draw::Stalemate)
    } else if pos.is_insufficient_material() {
        Some(Draw::Material)
    } else if times >= 3 {
        Some(Draw::Repetition)
    } else if pos.halfmoves() >= 100 {
        Some(Draw::FiftyMoves)
    } else {
        None
    };
    Ok(draw.map(|d| Over { points: 0.5, draw: Some(d) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{review::FittedModel, uci::Score};

    fn line(cp: i32, pv: &str) -> Line {
        Line { score: Score::Cp(cp), pv: pv.split(' ').map(str::to_owned).collect(), depth: 20 }
    }

    fn judged(fen: &str, uci: &str, before: &[Line], after: &[Line]) -> Judged {
        let place = Place { initial_fen: Some(fen), chess960: false, moves: &[], rating: None };
        judge(&place, uci, before, after, &FittedModel::for_speed(None), &Thresholds::default()).unwrap()
    }

    // White: Kg1, Rd1, pawns; Black: Kg8, Nd5, pawns. The rook can go to the open file or hang.
    const ROOK: &str = "6k1/5ppp/8/3n4/8/2P5/5PPP/3R2K1 w - - 0 1";

    #[test]
    fn an_inaccuracy_goes_on_and_a_mistake_is_taken_back() {
        let best = [line(300, "c3c4 d5f6")];
        let slow = judged(ROOK, "g2g3", &best, &[line(-220, "d5c3")]);
        assert_eq!(slow.class, MoveClass::Inaccuracy);
        assert!(!slow.taken_back && slow.facts.is_empty() && slow.ideas.is_none() && slow.line.is_empty());
        assert!(slow.loss > 0.05 && slow.loss <= 0.10, "{}", slow.loss);
        let bad = judged(ROOK, "g2g3", &best, &[line(-150, "d5c3")]);
        assert_eq!(bad.class, MoveClass::Mistake);
        assert!(bad.taken_back);
    }

    #[test]
    fn the_reason_is_about_the_move_and_never_about_the_better_one() {
        // Rd4 lets the pawn c5 take the rook; the better move would have won the knight.
        let fen = "6k1/5ppp/8/2pn4/8/2P5/5PPP/3R2K1 w - - 0 1";
        let r = judged(fen, "d1d4", &[line(500, "d1d5 g8f8")], &[line(400, "c5d4 c3d4")]);
        assert!(r.taken_back);
        assert!(matches!(r.facts.first(), Some(Fact::LosesMaterial { piece, .. }) if piece.piece == "rook"), "{:?}", r.facts);
        assert!(!r.facts.iter().any(|f| matches!(f, Fact::MissedMaterial { .. } | Fact::MissedMate { .. } | Fact::MissedPromotion { .. } | Fact::Positional { .. })));
        assert!(r.ideas.is_some_and(|i| i.best.is_none() && i.reply.is_some()));
    }

    #[test]
    fn a_missed_win_alone_is_no_reason() {
        let r = judged(ROOK, "g1f1", &[line(600, "d1d5 g8f8")], &[line(-50, "d5f6 d1d8 f6e8")]);
        assert!(r.taken_back);
        assert!(r.facts.iter().all(|f| matches!(f, Fact::EvalSwing { .. })), "{:?}", r.facts);
    }

    #[test]
    fn a_won_game_stays_won_without_the_quickest_mate() {
        // Mate in two let go at +15: rated a Miss in the review, no danger for the goal here.
        let fen = "6k1/5ppp/8/8/8/8/1Q3PPP/R5K1 w - - 0 1";
        let mate = [Line { score: Score::Mate(2), pv: vec!["a1a8".into()], depth: 20 }];
        let r = judged(fen, "h2h3", &mate, &[line(-1500, "h7h6")]);
        assert_eq!(r.class, MoveClass::Miss);
        assert!(!r.taken_back);
    }

    #[test]
    fn allowing_a_mate_is_the_whole_reason() {
        let fen = "6k1/5ppp/8/8/8/8/r4PPP/3R2K1 w - - 0 1";
        let r = judged(fen, "d1c1", &[line(0, "g2g3")], &[Line { score: Score::Mate(1), pv: vec!["a2a1".into()], depth: 20 }]);
        assert!(r.taken_back);
        assert!(matches!(r.facts.as_slice(), [Fact::AllowsMate { .. }]));
    }

    fn ends(fen: &str, moves: &str, mover: bool) -> Option<Over> {
        let moves: Vec<String> = moves.split_whitespace().map(str::to_owned).collect();
        over(Some(fen), false, &moves, mover).unwrap()
    }
    const fn drawn(why: Draw) -> Option<Over> {
        Some(Over { points: 0.5, draw: Some(why) })
    }

    #[test]
    fn mate_ends_the_game_for_the_side_that_gives_it() {
        let fen = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
        assert_eq!(ends(fen, "a1a8", true), Some(Over { points: 1.0, draw: None }));
        assert_eq!(ends(fen, "a1a8", false), Some(Over { points: 0.0, draw: None }));
        assert_eq!(ends(fen, "a1a7", true), None);
    }

    #[test]
    fn stalemate_is_a_draw_whoever_gives_it() {
        // Qg6 leaves the king on h8 without a move, not in check.
        let fen = "7k/8/5K2/8/8/8/8/6Q1 w - - 0 1";
        assert_eq!(ends(fen, "g1g6", true), drawn(Draw::Stalemate));
        assert_eq!(ends(fen, "g1g6", false), drawn(Draw::Stalemate));
        assert_eq!(ends(fen, "g1g7", true), Some(Over { points: 1.0, draw: None }));
    }

    #[test]
    fn the_same_position_for_the_third_time_is_a_draw() {
        let fen = "r5k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1";
        let round = "a1b1 a8b8 b1a1 b8a8";
        assert_eq!(ends(fen, round, false), None); // twice
        assert_eq!(ends(fen, &format!("{round} {round}"), false), drawn(Draw::Repetition));
        // With castling lost on the way it is not the same position.
        let castle = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        assert_eq!(ends(castle, &format!("{round} {round}"), false), None);
    }

    #[test]
    fn nothing_left_to_mate_with_and_fifty_moves_are_draws() {
        assert_eq!(ends("8/8/8/8/8/5k2/6p1/6K1 w - - 0 1", "", true), None);
        assert_eq!(ends("8/8/8/8/8/8/5kp1/7K w - - 0 1", "", false), None);
        assert_eq!(ends("8/8/8/8/3k4/8/6p1/6K1 w - - 0 1", "g1g2", true), drawn(Draw::Material));
        assert_eq!(ends("6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 99 80", "a1b1", true), drawn(Draw::FiftyMoves));
    }
}
