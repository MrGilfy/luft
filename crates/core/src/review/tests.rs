use super::*;
use crate::uci::Score;

fn line(cp: i32, pv: &[&str]) -> Line {
    Line { score: Score::Cp(cp), pv: pv.iter().map(|s| s.to_string()).collect(), depth: 20 }
}

fn moves(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn run(fen: Option<&str>, played: &[&str], lines: Vec<Vec<Line>>) -> Review {
    let moves = moves(played);
    let input = GameInput { initial_fen: fen, chess960: false, moves: &moves, lines: &lines, ratings: [None, None], user: None };
    review(&input, &LichessCurve, &Thresholds::default(), &Special::default()).unwrap()
}

/// A middlegame position out of book (Black to move after a quiet white move).
const MIDDLE: &str = "r2q1rk1/pp3ppp/2n5/3p4/3P4/2N5/PP3PPP/R2Q1RK1 w - - 0 15";

#[test]
fn book_moves_at_the_start() {
    let lines = vec![
        vec![line(30, &["e2e4"]), line(25, &["d2d4"])],
        vec![line(-30, &["e7e5"]), line(-35, &["c7c5"])],
        vec![line(30, &["g1f3"])],
    ];
    let r = run(None, &["e2e4", "e7e5"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Book);
    assert_eq!(r.moves[1].class, MoveClass::Book);
}

#[test]
fn best_excellent_and_blunder() {
    // 15. Qd3 (best), 15... a6 (Black's first line), 16. Qxh7+?? Kxh7 loses the queen.
    let lines = vec![
        vec![line(20, &["d1d3"]), line(15, &["f1e1"])],
        vec![line(-20, &["a7a6"]), line(-25, &["h7h6"])],
        vec![line(30, &["a1c1"]), line(25, &["f1e1"])],
        vec![line(800, &["g8h7"])],
    ];
    let r = run(Some(MIDDLE), &["d1d3", "a7a6", "d3h7"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Best);
    assert_eq!(r.moves[0].ep_loss, 0.0);
    assert_eq!(r.moves[1].class, MoveClass::Best, "a7a6 is Black's first line");
    assert_eq!(r.moves[2].class, MoveClass::Blunder, "{:?}", r.moves[2]);
    assert!(r.moves[2].ep_loss > 0.2);
    assert_eq!(r.moves[2].best_uci.as_deref(), Some("a1c1"));
    assert!(r.moves[2].accuracy < r.moves[0].accuracy);
    let white = &r.players[0];
    assert!(white.accuracy.unwrap() < 100.0);
}

#[test]
fn the_played_moves_own_line_is_used_when_it_was_searched() {
    // The played move is the second line: its score at the same depth decides.
    let lines = vec![vec![line(60, &["d1d3"]), line(40, &["f1e1"])], vec![line(-30, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines);
    let m = &r.moves[0];
    assert!((m.ep_after - LichessCurve.ep(Score::Cp(40), None)).abs() < 1e-9, "{m:?}");
    assert_eq!(m.class, MoveClass::Excellent);
}

#[test]
fn the_search_after_the_move_decides_when_the_two_contradict() {
    let mate = |n: i32, pv: &[&str]| Line { score: Score::Mate(n), ..line(0, pv) };
    // Two mates seen before the move; after the second one's first move the mate is not there.
    let lines = vec![vec![mate(4, &["d1d3"]), mate(5, &["f1e1"])], vec![line(-300, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines.clone());
    let m = &r.moves[0];
    assert!((m.ep_after - LichessCurve.ep(Score::Cp(300), None)).abs() < 1e-9, "{m:?}");
    assert_eq!(m.class, MoveClass::Blunder, "the mate was given away: {m:?}");
    assert!(m.contradicted, "searched again, deeper");
    // The other way round: a move that looked bad and is as good as the best one.
    let better = vec![vec![line(60, &["d1d3"]), line(-100, &["f1e1"])], vec![line(-70, &["a7a6"])]];
    assert_eq!(run(Some(MIDDLE), &["f1e1"], better).moves[0].class, MoveClass::Best);
    // The engine's own first choice stays Best: no better move is known.
    let r = run(Some(MIDDLE), &["d1d3"], lines);
    assert_eq!((r.moves[0].class, r.moves[0].ep_loss, r.moves[0].contradicted), (MoveClass::Best, 0.0, false));
}

#[test]
fn best_only_for_the_engines_move_or_the_same_evaluation() {
    // f1e1 is the second line with exactly the first line's evaluation: Best.
    let lines = vec![vec![line(30, &["d1d3"]), line(30, &["f1e1"])], vec![line(-30, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Best, "{:?}", r.moves[0]);
    // Evaluated better than the first line (the searches differ): Best as well.
    let lines = vec![vec![line(30, &["d1d3"]), line(34, &["f1e1"])], vec![line(-34, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Best, "{:?}", r.moves[0]);
    // One centipawn less: a loss of almost nothing, but not Best.
    let lines = vec![vec![line(30, &["d1d3"]), line(29, &["f1e1"])], vec![line(-29, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines);
    assert!(r.moves[0].ep_loss < 0.001, "{:?}", r.moves[0]);
    assert_eq!(r.moves[0].class, MoveClass::Excellent, "{:?}", r.moves[0]);
}

#[test]
fn no_best_for_a_slightly_worse_move_in_a_decided_position() {
    // At +14 almost every move loses less than a thousandth of an expected point; only the
    // engine's move (or one as good) is Best.
    let lines = vec![vec![line(1400, &["d1d3"]), line(1360, &["f1e1"])], vec![line(-1360, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines);
    assert!(r.moves[0].ep_loss < 0.001, "{:?}", r.moves[0]);
    assert_eq!(r.moves[0].class, MoveClass::Excellent, "{:?}", r.moves[0]);
    let lines = vec![vec![line(1400, &["d1d3"]), line(1360, &["f1e1"])], vec![line(-1400, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["d1d3"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Best);
}

#[test]
fn move_class_and_loss_classes() {
    let t = Thresholds::default();
    assert_eq!(move_class(true, Score::Cp(50), Score::Cp(-200), 0.3, &t), MoveClass::Best);
    assert_eq!(move_class(false, Score::Mate(3), Score::Mate(3), 0.0, &t), MoveClass::Best);
    assert_eq!(move_class(false, Score::Mate(3), Score::Mate(4), 0.0, &t), MoveClass::Excellent);
    assert_eq!(move_class(false, Score::Mate(3), Score::Mate(2), 0.0, &t), MoveClass::Best);
    assert_eq!(move_class(false, Score::Mate(-3), Score::Mate(-2), 0.0, &t), MoveClass::Excellent);
    assert_eq!(move_class(false, Score::Cp(9_500), Score::Mate(5), 0.0, &t), MoveClass::Best);
    assert_eq!(class_for_loss(0.0, &t), MoveClass::Excellent);
    assert_eq!(class_for_loss(t.excellent + 0.001, &t), MoveClass::Good);
    assert_eq!(class_for_loss(t.mistake + 0.001, &t), MoveClass::Blunder);
}

#[test]
fn forced_moves_are_not_rated() {
    // White king in check from the rook; g2 is covered by the bishop: Kh2 is the only move.
    let fen = "4k3/8/8/3b4/8/8/8/r6K w - - 0 1";
    let lines = vec![vec![line(-900, &["h1h2"])], vec![line(900, &["a1a2"])]];
    let moves = moves(&["h1h2"]);
    let input = GameInput { initial_fen: Some(fen), chess960: false, moves: &moves, lines: &lines, ratings: [None, None], user: None };
    let r = review(&input, &LichessCurve, &Thresholds::default(), &Special::default()).unwrap();
    assert_eq!(r.moves[0].class, MoveClass::Forced);
}

#[test]
fn only_good_move_is_great() {
    let lines = vec![vec![line(0, &["d1d3"]), line(-400, &["f1e1"])], vec![line(0, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["d1d3"], lines);
    assert!(r.moves[0].is_only_move);
    assert_eq!(r.moves[0].class, MoveClass::Great);
}

#[test]
fn a_plain_recapture_is_not_great() {
    // 15. Nxd5 Qxd5: only the queen can take back, and everything else loses the pawn and more.
    let lines = vec![
        vec![line(0, &["c3d5"]), line(-10, &["d1d3"])],
        vec![line(0, &["d8d5"]), line(-400, &["a7a6"])],
        vec![line(0, &["a2a3"])],
    ];
    let played = moves(&["c3d5", "d8d5"]);
    let input = GameInput { initial_fen: Some(MIDDLE), chess960: false, moves: &played, lines: &lines, ratings: [None, None], user: None };
    let r = review(&input, &LichessCurve, &Thresholds::default(), &Special::default()).unwrap();
    assert!(r.moves[1].is_only_move);
    assert_eq!(r.moves[1].class, MoveClass::Best, "{:?}", r.moves[1]);
    assert!(is_recapture(Some(MIDDLE), false, &played, 1));
    assert!(!is_recapture(Some(MIDDLE), false, &played, 0));
    // With recaptures allowed it would be Great.
    let special = Special { great_recaptures: true, ..Special::default() };
    let r = review(&input, &LichessCurve, &Thresholds::default(), &special).unwrap();
    assert_eq!(r.moves[1].class, MoveClass::Great);
}

#[test]
fn not_punishing_a_mistake_is_a_miss() {
    // White blunders (loses ~0.3), Black does not take the chance and gives most of it back.
    let lines = vec![
        vec![line(0, &["d1d3"]), line(-20, &["f1e1"])],
        vec![line(400, &["a7a6"]), line(0, &["h7h6"])],
        vec![line(30, &["a1c1"])],
    ];
    let r = run(Some(MIDDLE), &["d1b3", "h7h6"], lines);
    assert!(r.moves[0].class.is_problem(), "{:?}", r.moves[0]);
    assert_eq!(r.moves[1].class, MoveClass::Miss, "{:?}", r.moves[1]);
}

#[test]
fn a_sound_piece_sacrifice_is_brilliant() {
    // Greek gift: 8. Bxh7+ Kxh7 9. Ng5+ Kg8 10. Qh5 – White is a piece for a pawn down.
    let fen = "r1bq1rk1/pppn1ppp/4p3/3pP3/1b1P4/2NB1N2/PPP2PPP/R1BQK2R w KQ - 0 8";
    let lines = vec![
        vec![line(250, &["d3h7", "g8h7", "f3g5", "h7g8", "d1h5"]), line(30, &["e1g1"])],
        vec![line(-250, &["g8h7", "f3g5", "h7g8", "d1h5", "f8e8"])],
        vec![line(250, &["f3g5"])],
    ];
    let r = run(Some(fen), &["d3h7", "g8h7"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Brilliant, "{:?}", r.moves[0]);
    // Simply taking the bishop back is the best reply, not brilliant.
    assert_eq!(r.moves[1].class, MoveClass::Best);
}

/// 8. Bxh7+ in the Greek gift position, with the evaluation after it and of the best other move.
fn greek_gift(after: i32, alternative: i32, reply: &[&str]) -> MoveClass {
    let fen = "r1bq1rk1/pppn1ppp/4p3/3pP3/1b1P4/2NB1N2/PPP2PPP/R1BQK2R w KQ - 0 8";
    let mut lines = vec![line(after, &["d3h7"]), line(alternative, &["e1g1"])];
    lines.sort_by_key(|l| match l.score {
        Score::Cp(cp) => -cp,
        Score::Mate(_) => 0,
    });
    run(Some(fen), &["d3h7"], vec![lines, vec![line(-after, reply)]]).moves[0].class
}

#[test]
fn brilliant_when_the_piece_is_offered_even_if_it_is_not_taken() {
    assert_eq!(greek_gift(250, 30, &["g8h7"]), MoveClass::Brilliant);
    assert_eq!(greek_gift(250, 30, &["g8h8"]), MoveClass::Brilliant, "the king steps aside");
}

#[test]
fn brilliant_need_not_be_needed_but_must_be_good() {
    let brilliant = |after, alternative| greek_gift(after, alternative, &["g8h7"]) == MoveClass::Brilliant;
    assert!(brilliant(250, 200), "castling is about as good");
    assert!(brilliant(700, 400), "castling wins as well");
    assert!(brilliant(-40, -200), "about level");
    assert!(!brilliant(-60, -200), "worse after it");
    assert!(!brilliant(1500, 1200), "another move wins outright");
    // Not the best move: 0.02 expected points are about 22 centipawns around level.
    assert!(brilliant(30, 45));
    assert!(!brilliant(30, 60));
}

#[test]
fn brilliant_only_for_a_piece_offered_by_the_move() {
    let class = |fen: &str, played: &[&str]| {
        let lines = (0..=played.len()).map(|i| vec![line(if i % 2 == 0 { 100 } else { -100 }, &[played.get(i).copied().unwrap_or("a2a3")])]).collect();
        run(Some(fen), played, lines).moves.last().unwrap().class
    };
    // The knight on e5 can be taken by the d6 pawn. Going there offers it ...
    let fen = "4k3/8/3p4/8/8/5N2/P6P/4K3 w - - 0 30";
    assert_eq!(class(fen, &["f3e5"]), MoveClass::Brilliant);
    // ... leaving it there a move later does not, nor does a pawn offered.
    assert_ne!(class(fen, &["f3e5", "e8e7", "h2h3"]), MoveClass::Brilliant);
    assert_ne!(class("4k3/8/3p4/8/8/8/P3P2P/4K3 w - - 0 30", &["e2e4", "e8e7", "e4e5"]), MoveClass::Brilliant);
    // A protected knight against a knight is a trade.
    assert_ne!(class("4k3/8/2n5/8/3P4/5N2/P6P/4K3 w - - 0 30", &["f3e5"]), MoveClass::Brilliant);
    // Out of check: the king leaves the rook behind, nothing is offered on purpose.
    assert_ne!(class("4k3/8/8/8/8/6n1/4K3/7R w - - 0 30", &["e2f3"]), MoveClass::Brilliant);
    // A pinned pawn cannot take the knight.
    assert_ne!(class("3k4/8/3p4/8/8/5N2/P6P/3RK3 w - - 0 30", &["f3e5"]), MoveClass::Brilliant);
}

#[test]
fn key_moments_and_phases() {
    let lines = vec![
        vec![line(20, &["d1d3"]), line(15, &["f1e1"])],
        vec![line(-20, &["a7a6"])],
        vec![line(30, &["a1c1"])],
        vec![line(800, &["g8h7"])],
    ];
    let moves = moves(&["d1d3", "a7a6", "d3h7"]);
    let input = GameInput {
        initial_fen: Some(MIDDLE),
        chess960: false,
        moves: &moves,
        lines: &lines,
        ratings: [Some(1500), Some(1500)],
        user: Some(Side::White),
    };
    let r = review(&input, &FittedModel::for_speed(Some(crate::game::TimeClass::Blitz)), &Thresholds::default(), &Special::default())
        .unwrap();
    assert!(r.moves[2].is_key_moment, "the blunder");
    assert_eq!(r.moves[2].class, MoveClass::Blunder);
    assert!(!r.moves[0].is_key_moment && !r.moves[1].is_key_moment, "ordinary moves are no key moments");
    assert_eq!(r.middlegame_ply, Some(0), "eight majors and minors: middlegame from the start");
    assert_eq!(r.moves[0].phase, Phase::Middlegame);

    // Phase accuracy again from the stored lines: with every move, exactly the review's values.
    for side in [Side::White, Side::Black] {
        let p = r.players.iter().find(|p| p.color == side).unwrap();
        let again = phase_accuracy(Some(MIDDLE), false, &moves, &lines, &r, side, |_| true).unwrap();
        assert_eq!(again, [p.accuracy_opening, p.accuracy_middlegame, p.accuracy_endgame], "{side:?}");
    }
    // Without White's blunder (ply 3) only the first, best move counts.
    let kept = phase_accuracy(Some(MIDDLE), false, &moves, &lines, &r, Side::White, |ply| ply != 3).unwrap();
    assert!(kept[1].unwrap() > 99.0 && r.players[0].accuracy_middlegame.unwrap() < 80.0, "{kept:?} {:?}", r.players[0]);
}

#[test]
fn mate_ends_the_game() {
    // Back-rank mate: Rd8#. No lines are needed for the final position.
    let fen = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1";
    let lines = vec![vec![Line { score: Score::Mate(1), pv: vec!["d1d8".into()], depth: 5 }]];
    let r = run(Some(fen), &["d1d8"], lines);
    assert_eq!(r.moves[0].class, MoveClass::Best);
    assert_eq!(r.moves[0].ep_after, 1.0);
}

#[test]
fn no_problem_class_when_the_game_is_decided() {
    // At a low rating the fitted curve gives −9.5 only ~0.13; allowing a mate from there would
    // read as a Mistake. The game was lost before and after: no problem class.
    let run_low = |before: i32| {
        let moves = moves(&["a2a3"]);
        let lines = vec![
            vec![line(before, &["d1d3"]), Line { score: Score::Mate(-5), pv: vec!["a2a3".into()], depth: 20 }],
            vec![Line { score: Score::Mate(4), pv: vec!["a7a6".into()], depth: 20 }],
        ];
        let input = GameInput { initial_fen: Some(MIDDLE), chess960: false, moves: &moves, lines: &lines, ratings: [Some(600), Some(600)], user: None };
        let model = FittedModel::for_speed(Some(crate::game::TimeClass::Rapid));
        review(&input, &model, &Thresholds::default(), &Special::default()).unwrap()
    };
    let lost = run_low(-950);
    assert!(lost.moves[0].ep_loss > Thresholds::default().inaccuracy, "the fitted curve alone says Mistake: {:?}", lost.moves[0]);
    assert!(!lost.moves[0].class.is_problem(), "{:?}", lost.moves[0]);
    // From −3 the game was still open: allowing a mate stays an error.
    let open = run_low(-300);
    assert!(open.moves[0].class.is_problem(), "{:?}", open.moves[0]);
}

#[test]
fn short_mates_count_in_decided_positions_too() {
    let class = |before: Score, after: Score, played: &str| {
        let moves = moves(&[played]);
        let reply = Score::flip(after);
        let lines = vec![
            vec![Line { score: before, pv: vec!["d1d3".into()], depth: 20 }],
            vec![Line { score: reply, pv: vec!["a7a6".into()], depth: 20 }],
        ];
        let input = GameInput { initial_fen: Some(MIDDLE), chess960: false, moves: &moves, lines: &lines, ratings: [Some(600), Some(600)], user: None };
        let model = FittedModel::for_speed(Some(crate::game::TimeClass::Rapid));
        review(&input, &model, &Thresholds::default(), &Special::default()).unwrap().moves[0].class
    };
    for n in 1..=3 {
        assert_eq!(class(Score::Cp(-950), Score::Mate(-n), "a2a3"), MoveClass::Mistake, "mate in {n}");
    }
    assert!(!class(Score::Cp(-950), Score::Mate(-4), "a2a3").is_problem(), "a longer mate");
    assert!(!class(Score::Mate(-6), Score::Mate(-2), "a2a3").is_problem(), "the mate was forced before");
    assert_eq!(class(Score::Cp(-950), Score::Mate(-2), "d1d3"), MoveClass::Best, "nothing better there");
    // The winning side lets its own short mate go.
    for n in 1..=3 {
        assert_eq!(class(Score::Mate(n), Score::Cp(1500), "a2a3"), MoveClass::Miss, "mate in {n}");
    }
    assert!(!class(Score::Mate(4), Score::Cp(1500), "a2a3").is_problem(), "a longer mate");
    assert!(!class(Score::Mate(2), Score::Mate(6), "a2a3").is_problem(), "still a mate, only slower");
    assert_eq!(class(Score::Mate(2), Score::Mate(1), "d1d3"), MoveClass::Best);
}

#[test]
fn errors() {
    let lines = vec![vec![line(0, &["e2e4"])]];
    let moves = moves(&["e2e5"]);
    let input = GameInput { initial_fen: None, chess960: false, moves: &moves, lines: &lines, ratings: [None, None], user: None };
    assert!(matches!(review(&input, &LichessCurve, &Thresholds::default(), &Special::default()), Err(ReviewError::IllegalMove(..))));
    let moves = vec!["e2e4".to_string()];
    let input = GameInput { initial_fen: None, chess960: false, moves: &moves, lines: &[], ratings: [None, None], user: None };
    assert!(matches!(review(&input, &LichessCurve, &Thresholds::default(), &Special::default()), Err(ReviewError::MissingLines(0))));
}
