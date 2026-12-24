use shakmaty::{CastlingMode, fen::Fen};

use super::*;
use crate::review::{MoveReview, PlayerReview};

fn pos(fen: &str) -> Chess {
    fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap()
}

fn line(score: Score, pv: &[&str]) -> Line {
    Line { score, pv: pv.iter().map(|s| s.to_string()).collect(), depth: 20 }
}

/// Runs a builder on scripted searches, one list of lines per request.
fn build(fen: &str, searches: &[Vec<Line>]) -> (Result<Puzzle, Rejected>, Vec<Request>) {
    let mut b = Builder::new(pos(fen));
    let mut asked = Vec::new();
    for lines in searches {
        let Some(r) = b.request() else { break };
        asked.push(r);
        b.feed(lines);
    }
    assert_eq!(b.request(), None, "the script ended before the builder");
    (b.finish(), asked)
}

#[test]
fn only_move_rule() {
    let best = line(Score::Cp(300), &["a1a2"]);
    assert!(unique(&best, Some(&line(Score::Cp(0), &["a1a3"])), UNIQUE));
    // Both win: not unique.
    assert!(!unique(&line(Score::Cp(800), &["a1a2"]), Some(&line(Score::Cp(250), &["a1a3"])), UNIQUE));
    // A mate is unique only if the next best move does not mate as well; several mates in one
    // are all solutions.
    assert!(!unique(&line(Score::Mate(3), &["a1a2"]), Some(&line(Score::Mate(5), &["a1a3"])), UNIQUE));
    assert!(unique(&line(Score::Mate(1), &["a1a2"]), Some(&line(Score::Mate(1), &["a1a3"])), UNIQUE));
    assert!(!unique(&line(Score::Mate(1), &["a1a2"]), Some(&line(Score::Mate(2), &["a1a3"])), UNIQUE));
    assert!(!unique(&line(Score::Mate(2), &["a1a2"]), Some(&line(Score::Cp(900), &["a1a3"])), UNIQUE));
    assert!(unique(&line(Score::Mate(2), &["a1a2"]), Some(&line(Score::Cp(100), &["a1a3"])), UNIQUE));
    assert!(unique(&best, None, UNIQUE));
}

#[test]
fn a_back_rank_mate_in_one() {
    let (p, asked) = build("6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1", &[vec![line(Score::Mate(1), &["a1a8"]), line(Score::Cp(0), &["g1f1"])]]);
    let p = p.unwrap();
    assert_eq!(asked, [Request::Solver]);
    assert_eq!((p.kind, p.solution.as_slice()), (Kind::Win, ["a1a8".to_string()].as_slice()));
    for t in ["mate", "mateIn1", "backRankMate", "oneMove"] {
        assert!(p.themes.iter().any(|x| x == t), "{t}: {:?}", p.themes);
    }
}

#[test]
fn a_fork_line_ends_with_the_solver_move() {
    // Nc7+ forks king and rook, Kd7, Nxa8; then the solver's move is no longer unique, and the
    // reply before it is dropped. (The pawn keeps it from being a draw by too little material.)
    let (p, asked) = build(
        "r3k3/7p/8/1N6/8/8/8/4K3 w - - 0 1",
        &[
            vec![line(Score::Cp(500), &["b5c7", "e8d7", "c7a8"]), line(Score::Cp(0), &["e1e2"])],
            vec![line(Score::Cp(-500), &["e8d7", "c7a8"])],
            vec![line(Score::Cp(520), &["c7a8", "d7c8"]), line(Score::Cp(0), &["c7b5"])],
            vec![line(Score::Cp(-520), &["d7c8"])],
            vec![line(Score::Cp(500), &["e1e2"]), line(Score::Cp(490), &["e1d2"])],
        ],
    );
    let p = p.unwrap();
    assert_eq!(asked, [Request::Solver, Request::Reply, Request::Solver, Request::Reply, Request::Solver]);
    assert_eq!(p.solution, ["b5c7", "e8d7", "c7a8"]);
    assert!(p.themes.iter().any(|t| t == "fork"), "{:?}", p.themes);
    assert!(p.themes.iter().any(|t| t == "short"), "{:?}", p.themes);
}

#[test]
fn not_unique_or_not_winning_is_no_puzzle() {
    let fen = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
    let (p, _) = build(fen, &[vec![line(Score::Cp(500), &["a1a7"]), line(Score::Cp(450), &["a1a6"])]]);
    assert_eq!(p, Err(Rejected::NotUnique));
    let (p, _) = build(fen, &[vec![line(Score::Cp(-400), &["a1a7"]), line(Score::Cp(-900), &["a1a6"])]]);
    assert_eq!(p, Err(Rejected::NotWinningOrHolding));
}

#[test]
fn a_one_mover_must_win_a_piece() {
    // A rook move "wins" on the evaluation but takes nothing.
    let (p, _) = build(
        "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
        &[
            vec![line(Score::Cp(300), &["a1a7", "e8d8"]), line(Score::Cp(0), &["a1a6"])],
            vec![line(Score::Cp(-300), &["e8d8"])],
            vec![line(Score::Cp(300), &["a7b7"]), line(Score::Cp(290), &["a7a8"])],
        ],
    );
    assert_eq!(p, Err(Rejected::OneMoverTooSmall));
    // Taking a hanging queen is enough.
    let (p, _) = build(
        "4k3/8/8/8/8/8/q7/R3K3 w - - 0 1",
        &[
            vec![line(Score::Cp(900), &["a1a2", "e8d7"]), line(Score::Cp(-800), &["e1d1"])],
            vec![line(Score::Cp(-900), &["e8d7"])],
            vec![line(Score::Cp(900), &["a2a7"]), line(Score::Cp(890), &["a2a6"])],
        ],
    );
    let p = p.unwrap();
    assert_eq!(p.solution, ["a1a2"]);
    assert!(p.themes.iter().any(|t| t == "hangingPiece"), "{:?}", p.themes);
}

#[test]
fn a_defensive_one_mover() {
    let fen = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
    let after = |second: Line| {
        build(
            fen,
            &[
                vec![line(Score::Cp(0), &["e1e2"]), second],
                vec![line(Score::Cp(0), &["e8d8"])],
                vec![line(Score::Cp(0), &["a1a2"]), line(Score::Cp(0), &["a1a3"])],
            ],
        )
        .0
    };
    // The next best move gets mated: the only move that holds.
    let p = after(line(Score::Mate(-2), &["e1d1"])).unwrap();
    assert_eq!((p.kind, p.solution.as_slice()), (Kind::Hold, ["e1e2".to_string()].as_slice()));
    // The next best move is worse but loses nothing concrete: not a one-mover.
    assert_eq!(after(line(Score::Cp(-300), &["e1d1"])), Err(Rejected::OneMoverTooSmall));
}

#[test]
fn candidates_are_the_users_mistakes_with_one_clear_move() {
    let mv = |ply: u32, color: Side, class: MoveClass| MoveReview {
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
    };
    let review = Review {
        moves: vec![mv(1, Side::White, MoveClass::Blunder), mv(2, Side::Black, MoveClass::Blunder), mv(3, Side::White, MoveClass::Mistake), mv(4, Side::Black, MoveClass::Good), mv(5, Side::White, MoveClass::Miss)],
        players: Vec::<PlayerReview>::new(),
        middlegame_ply: None,
        endgame_ply: None,
    };
    let two = |a: i32, b: i32| vec![line(Score::Cp(a), &["e2e4"]), line(Score::Cp(b), &["d2d4"])];
    let lines = vec![
        two(400, 0),  // 1. White's blunder: one clear winning move.
        two(300, 0),  // 1… Black's: not the user's.
        two(400, 350), // 2. Two winning moves: no.
        two(-350, 0), // 2… the opponent's move, from Black's view: White was at +3.5 before 3.
        two(500, 0),  // 3. White was already winning before Black's last move: no.
    ];
    let c = candidates(&review, &lines, Side::White);
    assert_eq!(c.iter().map(|c| c.index).collect::<Vec<_>>(), [0]);
}

#[test]
fn a_long_mate_cut_off_has_no_mate_theme() {
    // Mate in 9 found (Rxa2 takes the queen), but the solution stops after the first move (the
    // next one is not unique): a winning line, not a mate puzzle.
    let (p, _) = build(
        "4k3/8/8/8/8/8/q7/R3K3 w - - 0 1",
        &[
            vec![line(Score::Mate(9), &["a1a2", "e8d8"]), line(Score::Cp(-800), &["e1d1"])],
            vec![line(Score::Mate(-8), &["e8d8"])],
            vec![line(Score::Mate(8), &["e1e2"]), line(Score::Mate(9), &["e1d2"])],
        ],
    );
    let p = p.unwrap();
    assert!(p.themes.iter().any(|t| t == "hangingPiece"), "{:?}", p.themes);
    assert!(!p.themes.iter().any(|t| t.starts_with("mate")), "{:?}", p.themes);
    assert_eq!(position_key(&pos("4k3/8/8/8/8/8/8/R3K3 w - - 7 31")), "4k3/8/8/8/8/8/8/R3K3 w - -");
}

#[test]
fn a_one_mover_with_a_proven_reason() {
    // Rb7 threatens Rb8 mate; the mate is cut off (the second solver move is not unique), and
    // the move takes nothing. The explanation proves the mate threat: a one-mover after all.
    let (p, _) = build(
        "6k1/5ppp/b7/8/8/8/5PPP/1R4K1 w - - 0 1",
        &[
            vec![line(Score::Mate(2), &["b1b7", "a6b5", "b7b8"]), line(Score::Cp(0), &["g1f1"])],
            vec![line(Score::Mate(-1), &["a6b5", "b7b8"])],
            vec![line(Score::Mate(1), &["b7b8"]), line(Score::Mate(2), &["b7c7"])],
        ],
    );
    let p = p.unwrap();
    assert_eq!(p.solution, ["b1b7"]);
    assert!(matches!(p.reason, Some(Fact::Mates { moves: 2, .. })), "{:?}", p.reason);
    assert!(!p.themes.iter().any(|t| t.starts_with("mate")), "{:?}", p.themes);
    // The same with a next best move that still wins: the gap is not large enough.
    let (p, _) = build(
        "6k1/5ppp/b7/8/8/8/5PPP/1R4K1 w - - 0 1",
        &[
            vec![line(Score::Mate(2), &["b1b7", "a6b5", "b7b8"]), line(Score::Cp(250), &["g1f1"])],
            vec![line(Score::Mate(-1), &["a6b5", "b7b8"])],
            vec![line(Score::Mate(1), &["b7b8"]), line(Score::Mate(2), &["b7c7"])],
        ],
    );
    assert_eq!(p, Err(Rejected::OneMoverTooSmall));
}

#[test]
fn a_recapture_ends_the_solution() {
    // Rxd5 wins the queen; after Rxd5 the solver's Rxd5 only takes back: the solution is Rxd5.
    let (p, asked) = build(
        "3rk3/8/8/3q4/8/8/3R4/3RK3 w - - 0 1",
        &[
            vec![line(Score::Cp(900), &["d2d5", "d8d5", "d1d5"]), line(Score::Cp(-200), &["e1e2"])],
            vec![line(Score::Cp(-900), &["d8d5", "d1d5"])],
            vec![line(Score::Cp(900), &["d1d5"]), line(Score::Cp(0), &["e1e2"])],
        ],
    );
    assert_eq!(asked.len(), 3);
    let p = p.unwrap();
    assert_eq!(p.solution, ["d2d5"]);
    assert!(matches!(p.reason, Some(Fact::WinsMaterial { .. })), "{:?}", p.reason);
}

#[test]
fn material_keys() {
    assert_eq!(material_key(&pos("8/1R6/3K4/8/7k/6p1/8/8 w - - 2 56")), "KRvKP");
    assert_eq!(material_key(&pos("8/8/3R4/8/6k1/4p3/K7/8 w - - 4 61")), "KRvKP");
}

#[test]
fn as_good_as_the_solution() {
    assert!(as_good(Kind::Win, Score::Cp(800), Score::Cp(700)));
    assert!(as_good(Kind::Win, Score::Mate(3), Score::Mate(5)));
    assert!(!as_good(Kind::Win, Score::Cp(500), Score::Cp(100)), "no longer winning");
    assert!(!as_good(Kind::Win, Score::Mate(2), Score::Cp(250)), "too far behind a mate");
    assert!(as_good(Kind::Hold, Score::Cp(0), Score::Cp(-30)));
    assert!(!as_good(Kind::Hold, Score::Cp(0), Score::Cp(-400)));
}
