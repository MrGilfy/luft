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
    let lines = vec![vec![line(60, &["d1d3"]), line(40, &["f1e1"])], vec![line(-300, &["a7a6"])]];
    let r = run(Some(MIDDLE), &["f1e1"], lines);
    let m = &r.moves[0];
    assert!((m.ep_after - LichessCurve.ep(Score::Cp(40), None)).abs() < 1e-9, "{m:?}");
    assert_eq!(m.class, MoveClass::Excellent);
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

#[test]
fn no_brilliant_for_a_sacrifice_that_only_holds_or_is_not_needed() {
    let fen = "r1bq1rk1/pppn1ppp/4p3/3pP3/1b1P4/2NB1N2/PPP2PPP/R1BQK2R w KQ - 0 8";
    let sacrifice = |after: i32, alternative: i32| {
        let lines = vec![
            vec![line(after, &["d3h7", "g8h7", "f3g5", "h7g8", "d1h5"]), line(alternative, &["e1g1"])],
            vec![line(-after, &["g8h7", "f3g5", "h7g8", "d1h5", "f8e8"])],
            vec![line(after, &["f3g5"])],
        ];
        run(Some(fen), &["d3h7", "g8h7"], lines).moves[0].class
    };
    assert_eq!(sacrifice(250, 30), MoveClass::Brilliant);
    // It ends level: no Brilliant, even when everything else is worse.
    assert_ne!(sacrifice(0, -200), MoveClass::Brilliant);
    // Castling wins as well: the game is already won without it.
    assert_ne!(sacrifice(700, 400), MoveClass::Brilliant);
    // Castling is about as good: the sacrifice is not needed.
    assert_ne!(sacrifice(250, 200), MoveClass::Brilliant);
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
        let input = GameInput { initial_fen: Some(MIDDLE), chess960: false, moves: &moves, lines: &lines, ratings: [Some(520), Some(520)], user: None };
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
fn errors() {
    let lines = vec![vec![line(0, &["e2e4"])]];
    let moves = moves(&["e2e5"]);
    let input = GameInput { initial_fen: None, chess960: false, moves: &moves, lines: &lines, ratings: [None, None], user: None };
    assert!(matches!(review(&input, &LichessCurve, &Thresholds::default(), &Special::default()), Err(ReviewError::IllegalMove(..))));
    let moves = vec!["e2e4".to_string()];
    let input = GameInput { initial_fen: None, chess960: false, moves: &moves, lines: &[], ratings: [None, None], user: None };
    assert!(matches!(review(&input, &LichessCurve, &Thresholds::default(), &Special::default()), Err(ReviewError::MissingLines(0))));
}
