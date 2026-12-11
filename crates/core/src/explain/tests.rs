use shakmaty::{CastlingMode, Chess, Position, fen::Fen};

use super::*;
use crate::review::{Line, MoveClass};
use crate::uci::Score;

fn pos(fen: &str) -> Chess {
    fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap()
}

fn line(score: Score, pv: &[&str]) -> Line {
    Line { score, pv: pv.iter().map(|s| s.to_string()).collect(), depth: 20 }
}

fn facts(fen: &str, played: &str, class: MoveClass, best: Line, reply: Line) -> Vec<Fact> {
    let before = pos(fen);
    explain(&Input {
        before: &before,
        ply: 21,
        played,
        previous: None,
        class,
        lines_before: &[best],
        lines_after: &[reply],
    })
}

/// Facts about a good move: `lines`: the lines before it (best first), `reply`: the line after it.
fn praise(fen: &str, previous: Option<&str>, played: &str, class: MoveClass, lines: &[Line], reply: Line) -> Vec<Fact> {
    let before = pos(fen);
    // The move before only matters as a capture onto a square: a stand-in is enough.
    let previous = previous.map(|u| {
        let to: Square = u[2..4].parse().unwrap();
        Move::Normal { role: Role::Knight, from: Square::A1, capture: Some(Role::Knight), to, promotion: None }
    });
    explain_move(&Input { before: &before, ply: 21, played, previous, class, lines_before: lines, lines_after: &[reply] })
}

fn piece(p: &PieceAt) -> (&str, &str) {
    (p.piece, p.square.as_str())
}

#[test]
fn see_counts_defenders_and_x_rays() {
    // Pawn takes a knight defended by a pawn: +3 −1.
    let p = pos("4k3/8/3p4/4n3/3P4/8/8/4K3 w - - 0 1");
    assert_eq!(see(p.board(), "d4".parse().unwrap(), "e5".parse().unwrap()), 2);
    // Rook takes a pawn defended by a rook: loses the exchange.
    let p = pos("4r1k1/8/8/4p3/8/8/8/4R1K1 w - - 0 1");
    assert_eq!(see(p.board(), "e1".parse().unwrap(), "e5".parse().unwrap()), -4);
    // Doubled rooks (x-ray) against a single defender: the pawn falls.
    let p = pos("4r1k1/8/8/4p3/8/8/4R3/4R1K1 w - - 0 1");
    assert_eq!(see(p.board(), "e2".parse().unwrap(), "e5".parse().unwrap()), 1);
}

#[test]
fn a_moved_piece_left_hanging() {
    // 3. Nd4?? exd4: the knight walks into the pawn.
    let f = facts(
        "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
        "f3d4",
        MoveClass::Blunder,
        line(Score::Cp(40), &["f1b5", "a7a6"]),
        line(Score::Cp(250), &["e5d4", "c2c3"]),
    );
    let Fact::LosesMaterial { amount, piece: p, motif, already, line, .. } = &f[0] else { panic!("{f:?}") };
    assert!(*amount >= 2, "{amount}");
    assert_eq!(piece(p), ("knight", "d4"));
    assert!(!already);
    let Some(Motif::Hanging { moved: true, by, .. }) = motif else { panic!("{motif:?}") };
    assert_eq!(by.piece, "pawn");
    assert_eq!(line.san[line.key], "exd4");
    assert_eq!(line.from_ply, 22);
}

#[test]
fn allowing_a_knight_fork() {
    // Qh6?? gives up c2: Nc2+ forks king and rook.
    let f = facts(
        "r3k3/8/8/8/1n6/8/P2Q4/R3K3 w Q - 0 1",
        "d2h6",
        MoveClass::Blunder,
        line(Score::Cp(0), &["a2a3"]),
        line(Score::Cp(300), &["b4c2", "e1d1", "c2a1"]),
    );
    let Fact::LosesMaterial { piece: p, motif, line, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("rook", "a1"));
    let Some(Motif::Fork { by, targets, check }) = motif else { panic!("{motif:?}") };
    assert_eq!((by.piece, by.square.as_str()), ("knight", "c2"));
    assert!(*check);
    assert!(targets.iter().any(|t| t.piece == "king") && targets.iter().any(|t| t.piece == "rook"));
    // The key move is the capture; the fork is the move that sets it up.
    assert_eq!(line.san[line.key], "Nxa1");
    assert_eq!(line.motif.map(|i| line.san[i].as_str()), Some("Nc2+"));
}

#[test]
fn a_pinned_piece_is_lost() {
    // h3?? lets ...d4 win the knight pinned on c3.
    let f = facts(
        "4k3/8/8/3p4/1b6/2N5/7P/4K3 w - - 0 1",
        "h2h3",
        MoveClass::Blunder,
        line(Score::Cp(-50), &["e1d2"]),
        line(Score::Cp(300), &["d5d4", "h3h4", "d4c3"]),
    );
    let Fact::LosesMaterial { piece: p, motif, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("knight", "c3"));
    let Some(Motif::Pin { by, behind, absolute, .. }) = motif else { panic!("{motif:?}") };
    assert_eq!((by.piece, behind.piece, *absolute), ("bishop", "king", true));
}

#[test]
fn walking_into_a_skewer() {
    // ...Ke5?? Rh5+ and the queen on b5 falls.
    let f = facts(
        "8/8/4k3/1q6/8/8/8/K6R b - - 0 1",
        "e6e5",
        MoveClass::Blunder,
        line(Score::Cp(800), &["e6d6"]),
        line(Score::Cp(500), &["h1h5", "e5d4", "h5b5"]),
    );
    let Fact::LosesMaterial { piece: p, motif, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("queen", "b5"));
    let Some(Motif::Skewer { by, front, behind }) = motif else { panic!("{motif:?}") };
    assert_eq!((by.piece, front.piece, behind.piece), ("rook", "king", "queen"));
}

#[test]
fn a_missed_discovered_attack() {
    // Bd5+ uncovers the rook on the queen.
    let f = facts(
        "6k1/4q3/8/8/4B3/8/8/K3R3 w - - 0 1",
        "a1b2",
        MoveClass::Miss,
        line(Score::Cp(900), &["e4d5", "g8h8", "e1e7"]),
        line(Score::Cp(0), &["g8f8"]),
    );
    let Fact::MissedMaterial { amount, piece: p, motif, line, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(*amount, 9);
    assert_eq!(piece(p), ("queen", "e7"));
    let Some(Motif::DiscoveredAttack { moved, by, target, check }) = motif else { panic!("{motif:?}") };
    assert_eq!((moved.piece, by.piece, target.piece, *check), ("bishop", "rook", "queen", true));
    assert_eq!(line.san[line.key], "Rxe7");
    assert_eq!(line.motif.map(|i| line.san[i].as_str()), Some("Bd5+"));
    assert_eq!(line.from_ply, 21);
}

#[test]
fn a_missed_hanging_piece() {
    let f = facts(
        "4k3/8/8/4n3/3P4/8/8/4K3 w - - 0 1",
        "e1d2",
        MoveClass::Miss,
        line(Score::Cp(400), &["d4e5"]),
        line(Score::Cp(-80), &["e5c4"]),
    );
    let Fact::MissedMaterial { piece: p, motif, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("knight", "e5"));
    assert!(matches!(motif, Some(Motif::Hanging { moved: false, .. })), "{motif:?}");
}

#[test]
fn back_rank_mate_allowed_and_missed() {
    // Rb7?? leaves the first rank: ...Rd1#.
    let f = facts(
        "3r2k1/5ppp/8/8/8/8/5PPP/1R4K1 w - - 0 1",
        "b1b7",
        MoveClass::Blunder,
        line(Score::Cp(0), &["h2h3"]),
        line(Score::Mate(1), &["d8d1"]),
    );
    assert!(matches!(&f[..], [Fact::AllowsMate { moves: 1, back_rank: true, .. }]), "{f:?}");
    // Rxd8# was there; h3 misses it.
    let f = facts(
        "3r2k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
        "h2h3",
        MoveClass::Miss,
        line(Score::Mate(1), &["d1d8"]),
        line(Score::Cp(0), &["g8f8"]),
    );
    assert!(matches!(&f[..], [Fact::MissedMate { moves: 1, back_rank: true, .. }]), "{f:?}");
}

#[test]
fn mate_is_not_missed_by_another_mating_move() {
    // Both moves mate: nothing to explain about a missed mate.
    let f = facts(
        "6k1/5ppp/8/8/8/8/8/R2R2K1 w - - 0 1",
        "d1d8",
        MoveClass::Best,
        line(Score::Mate(1), &["a1a8"]),
        line(Score::Mate(-1), &[]),
    );
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn without_a_proven_fact_only_the_evaluation() {
    let f = facts(
        "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1",
        "e1d1",
        MoveClass::Inaccuracy,
        line(Score::Cp(300), &["e2e4"]),
        line(Score::Cp(-150), &["e8d7"]),
    );
    assert_eq!(f, vec![Fact::EvalSwing { best: Score::Cp(300), played: Score::Cp(150) }]);
    // From White's point of view, like the evaluation bar, also when Black moves.
    let f = facts(
        "4k3/4p3/8/8/8/8/8/4K3 b - - 0 1",
        "e8d8",
        MoveClass::Inaccuracy,
        line(Score::Cp(300), &["e7e5"]),
        line(Score::Cp(-150), &["e1d2"]),
    );
    assert_eq!(f, vec![Fact::EvalSwing { best: Score::Cp(-300), played: Score::Cp(-150) }]);
}

#[test]
fn a_piece_taken_by_a_cheaper_one() {
    // 3. Qxc6?? dxc6: the queen takes a defended knight and is lost to a pawn.
    let f = facts(
        "r1bqkbnr/pppp1ppp/2n5/4p3/Q3P3/8/PPPP1PPP/RNB1KBNR w KQkq - 2 3",
        "a4c6",
        MoveClass::Blunder,
        line(Score::Cp(0), &["g1f3"]),
        line(Score::Cp(600), &["d7c6", "g1f3"]),
    );
    let Fact::LosesMaterial { piece: p, motif, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("queen", "c6"));
    let Some(Motif::Hanging { by, moved: true, .. }) = motif else { panic!("{motif:?}") };
    assert_eq!((by.piece, by.square.as_str()), ("pawn", "d7"));
}

#[test]
fn a_piece_that_was_already_hanging() {
    // The e4 pawn was attacked before h3 as well: the move does not deal with it.
    let f = facts(
        "4k3/8/5n2/8/4P3/8/7P/4K3 w - - 0 1",
        "h2h3",
        MoveClass::Inaccuracy,
        line(Score::Cp(0), &["e4e5", "f6d5"]),
        line(Score::Cp(150), &["f6e4", "e1e2"]),
    );
    let Fact::LosesMaterial { piece: p, already, motif, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("pawn", "e4"));
    assert!(already);
    assert!(matches!(motif, Some(Motif::Hanging { moved: false, .. })), "{motif:?}");
}

#[test]
fn material_only_from_pieces_already_on_the_board() {
    // The a4 pawn only gets there during the line: no material fact, only the evaluation.
    let f = facts(
        "4k3/1p6/8/8/8/8/P7/4K3 w - - 0 1",
        "e1e2",
        MoveClass::Inaccuracy,
        line(Score::Cp(0), &["a2a4"]),
        line(Score::Cp(200), &["b7b5", "a2a4", "b5a4"]),
    );
    // (Black's pawn on a4 is passed after the line: a positional hint, not material.)
    assert!(matches!(&f[..], [Fact::EvalSwing { .. }, Fact::Positional { hints, .. }] if hints == &[Hint::PassedPawn { file: 'a' }]), "{f:?}");
}

#[test]
fn a_pawn_does_not_explain_a_lost_game() {
    // The line wins a pawn, but the evaluation drops by five: not the reason.
    let f = facts(
        "4k3/8/5n2/8/4P3/8/7P/4K3 w - - 0 1",
        "h2h3",
        MoveClass::Blunder,
        line(Score::Cp(0), &["e4e5", "f6d5"]),
        line(Score::Cp(500), &["f6e4", "e1e2"]),
    );
    assert!(matches!(&f[..], [Fact::EvalSwing { .. }]), "{f:?}");
}

#[test]
fn allowing_a_promotion() {
    // Kd4?? lets the a-pawn run; Kb3 would have caught it.
    let f = facts(
        "7k/8/8/8/8/p1K5/8/8 w - - 0 1",
        "c3d4",
        MoveClass::Blunder,
        line(Score::Cp(0), &["c3b3", "a3a2", "b3a2"]),
        line(Score::Cp(800), &["a3a2", "d4c5", "a2a1q"]),
    );
    let [Fact::AllowsPromotion { pawn, square, line }] = &f[..] else { panic!("{f:?}") };
    assert_eq!(square, "a1");
    assert_eq!((pawn.piece, pawn.square.as_str(), pawn.color), ("pawn", "a3", "black"));
    assert_eq!(line.san[line.key], "a1=Q");
}

#[test]
fn allowing_mate_is_the_only_fact() {
    // Rxb3 won a knight, but Rb2?? allows ...Rd1#: only the mate is told.
    let f = facts(
        "3r2k1/5ppp/8/8/8/1n6/5PPP/1R4K1 w - - 0 1",
        "b1b2",
        MoveClass::Blunder,
        line(Score::Cp(300), &["b1b3"]),
        line(Score::Mate(1), &["d8d1"]),
    );
    assert!(matches!(&f[..], [Fact::AllowsMate { moves: 1, back_rank: true, .. }]), "{f:?}");
}

#[test]
fn back_rank_mate_needs_a_blocked_king() {
    let mate = |fen: &str, uci: &str| Walk::new(&pos(fen), &[uci.to_string()], 1).back_rank_mate();
    assert!(mate("3r2k1/5ppp/8/8/8/8/5PPP/6K1 b - - 0 1", "d8d1"));
    // Mated on the first rank, but the squares in front of the king are free (attacked).
    assert!(!mate("3rk3/8/8/8/3q4/8/5P2/4K3 b - - 0 1", "d4d1"));
}

#[test]
fn a_trade_is_not_a_loss() {
    // Bxc6 dxc6: bishop for knight, no material fact.
    let f = facts(
        "r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 4",
        "b5c6",
        MoveClass::Inaccuracy,
        line(Score::Cp(40), &["b5a4", "g8f6"]),
        line(Score::Cp(-10), &["d7c6", "e1g1"]),
    );
    assert!(f.iter().all(|x| !matches!(x, Fact::LosesMaterial { .. })), "{f:?}");
}

/// Regression measure on the Lichess puzzle sample (CC0): how often the motif of a puzzle is
/// found on its solution line. Run with `--nocapture` to see the table.
#[test]
fn puzzle_sample_motifs() {
    use std::collections::BTreeMap;
    let data = include_str!("../../tests/data/puzzles.csv");
    let mut hit: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut false_pos: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for row in data.lines().skip(1) {
        let cols: Vec<&str> = row.split(',').collect();
        let (fen, moves, themes) = (cols[1], cols[2], cols[4]);
        let themes: Vec<&str> = themes.split(' ').collect();
        let mut p = pos(fen);
        let ucis: Vec<&str> = moves.split(' ').collect();
        let first = parse(&p, ucis[0]).unwrap();
        p.play_unchecked(first);
        let solver = p.turn();
        let pv: Vec<String> = ucis[1..].iter().map(|s| s.to_string()).collect();
        let walk = Walk::new(&p, &pv, 1);
        let found = motifs::win(&walk, solver, &[], None).and_then(|w| w.motif);
        let kind = |m: &Option<Motif>| match m {
            Some(Motif::Fork { .. }) => "fork",
            Some(Motif::Pin { .. }) => "pin",
            Some(Motif::Skewer { .. }) => "skewer",
            Some(Motif::Hanging { .. }) => "hangingPiece",
            Some(Motif::DiscoveredAttack { .. }) => "discoveredAttack",
            Some(Motif::RemovesDefender { lured: false, .. }) => "capturingDefender",
            Some(Motif::RemovesDefender { lured: true, .. }) => "deflection",
            Some(Motif::Threat { .. }) => "threat",
            Some(Motif::PinBreaks { .. }) => "pinBreaks",
            Some(Motif::Trapped { .. }) => "trappedPiece",
            None => "",
        };
        let detected = |theme: &str| match theme {
            "backRankMate" => walk.back_rank_mate(),
            "mateIn2" => walk.end.is_checkmate(),
            t => kind(&found) == t,
        };
        for t in ["fork", "pin", "skewer", "hangingPiece", "discoveredAttack", "backRankMate", "mateIn2", "capturingDefender", "deflection", "trappedPiece"] {
            let has = themes.contains(&t);
            let e = if has { hit.entry(t).or_default() } else { false_pos.entry(t).or_default() };
            e.1 += 1;
            if detected(t) {
                e.0 += 1;
            }
        }
    }
    let rate = |(a, b): (u32, u32)| if b == 0 { 0.0 } else { a as f64 / b as f64 };
    println!("motif              found   reported without the theme");
    for (t, v) in &hit {
        println!("{t:<18} {:>5.0} %  {:>5.1} %", rate(*v) * 100.0, rate(false_pos[t]) * 100.0);
    }
    // Floors measured on 2026-12-02, a little below the result, so a
    // change that makes detection worse fails here. Lichess tags a pin whenever one helps the
    // solution (mates, a pinned defender); a pin is only named here when the pinned piece
    // itself is lost, hence the low rate.
    let floor = [
        ("fork", 0.55),
        ("skewer", 0.85),
        ("hangingPiece", 0.8),
        ("discoveredAttack", 0.58),
        ("pin", 0.03),
        ("backRankMate", 0.95),
        ("mateIn2", 0.95),
        ("trappedPiece", 0.65),
    ];
    for (t, min) in floor {
        assert!(rate(hit[t]) >= min, "{t}: {:.2} < {min}", rate(hit[t]));
    }
    // Motifs (not mates) named where the puzzle does not have that theme: rare.
    for t in ["fork", "skewer", "hangingPiece", "discoveredAttack", "pin", "trappedPiece"] {
        assert!(rate(false_pos[t]) <= 0.1, "{t}: {:.2} reported without the theme", rate(false_pos[t]));
    }
}

/// Development aid: what the detector says on the puzzles of one theme
/// (`THEME=fork cargo test -p luft-core debug_theme -- --ignored --nocapture`).
#[test]
#[ignore]
fn debug_theme() {
    let theme = std::env::var("THEME").unwrap_or_else(|_| "pin".into());
    // `FOUND=trapped`: instead the puzzles without the theme where this motif is named.
    let found = std::env::var("FOUND").ok();
    let data = include_str!("../../tests/data/puzzles.csv");
    for row in data.lines().skip(1) {
        let cols: Vec<&str> = row.split(',').collect();
        if found.is_none() != cols[4].split(' ').any(|t| t == theme) {
            continue;
        }
        let mut p = pos(cols[1]);
        let ucis: Vec<&str> = cols[2].split(' ').collect();
        let first = parse(&p, ucis[0]).unwrap();
        p.play_unchecked(first);
        let solver = p.turn();
        let pv: Vec<String> = ucis[1..].iter().map(|s| s.to_string()).collect();
        let walk = Walk::new(&p, &pv, 1);
        let w = motifs::win(&walk, solver, &[], None);
        if let Some(f) = &found
            && !w.as_ref().and_then(|w| w.motif.as_ref()).is_some_and(|m| format!("{m:?}").to_lowercase().starts_with(f.as_str()))
        {
            continue;
        }
        let fen = shakmaty::fen::Fen::from_position(&p, shakmaty::EnPassantMode::Legal);
        println!("{} {} | {} | {:?} {:?}", cols[0], fen, walk.san.join(" "), w.as_ref().map(|w| w.piece.square.clone()), w.and_then(|w| w.motif));
    }
}

#[test]
fn a_brilliant_sacrifice_for_mate() {
    // Qg8+!! Rxg8 Nf7#: the queen is given up for a smothered mate.
    let f = praise(
        "r6k/6pp/7N/3Q4/8/8/8/6K1 w - - 0 1",
        None,
        "d5g8",
        MoveClass::Brilliant,
        &[line(Score::Mate(2), &["d5g8", "a8g8", "h6f7"])],
        line(Score::Mate(-1), &["a8g8", "h6f7"]),
    );
    let [Fact::Sacrifice { piece: p, line }, Fact::Mates { moves, back_rank, line: mate }] = &f[..] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("queen", "g8"));
    assert_eq!(line.san[line.key], "Rxg8");
    assert_eq!(line.from_ply, 21);
    assert_eq!((*moves, *back_rank), (2, false));
    let mate = mate.as_ref().unwrap();
    assert_eq!(mate.san[mate.key], "Nf7#");
}

#[test]
fn the_only_move_against_a_fork() {
    // a3! is the only move: after Qh6 instead, Nc2+ forks king and rook.
    let f = praise(
        "r3k3/8/8/8/1n6/8/P2Q4/R3K3 w Q - 0 1",
        None,
        "a2a3",
        MoveClass::Great,
        &[line(Score::Cp(0), &["a2a3", "b4c6"]), line(Score::Cp(-300), &["d2h6", "b4c2", "e1d1", "c2a1"])],
        line(Score::Cp(0), &["b4c6"]),
    );
    let Fact::OnlyMove { line, reason, best, second } = &f[0] else { panic!("{f:?}") };
    assert_eq!((*best, *second), (Score::Cp(0), Score::Cp(-300)));
    // The line starts with the next best move; the key is the capture that punishes it.
    assert_eq!((line.from_ply, line.san[0].as_str(), line.san[line.key].as_str()), (21, "Qh6", "Nxa1"));
    assert_eq!(line.motif.map(|i| line.san[i].as_str()), Some("Nc2+"));
    let Some(Fact::LosesMaterial { piece: p, motif: Some(Motif::Fork { .. }), line: inner, .. }) = reason.as_deref() else { panic!("{reason:?}") };
    assert_eq!(piece(p), ("rook", "a1"));
    assert_eq!(inner, line);
}

#[test]
fn a_great_move_that_wins_material() {
    // Nc7+! forks king and rook; any other move wins nothing.
    let f = praise(
        "r3k3/8/8/1N6/8/8/7P/4K3 w - - 0 1",
        None,
        "b5c7",
        MoveClass::Great,
        &[line(Score::Cp(500), &["b5c7", "e8d7", "c7a8"]), line(Score::Cp(0), &["e1d2"])],
        line(Score::Cp(-500), &["e8d7", "c7a8"]),
    );
    // The next best move only fails by not winning: the win is the whole story.
    let [Fact::WinsMaterial { amount, piece: p, motif: Some(Motif::Fork { .. }), back: false, line, .. }] = &f[..] else { panic!("{f:?}") };
    assert_eq!(*amount, 5);
    assert_eq!(piece(p), ("rook", "a8"));
    assert_eq!((line.san[line.key].as_str(), line.motif.map(|i| line.san[i].as_str())), ("Nxa8", Some("Nc7+")));
}

#[test]
fn a_recapture_wins_nothing() {
    // Black just took on d4; exd4 takes back, it wins nothing.
    let lines = [line(Score::Cp(0), &["e3d4", "e8d7"]), line(Score::Cp(-300), &["d1d2", "d4e3"])];
    let f = praise("4k3/8/8/8/3b4/4P3/8/3QK3 w - - 0 1", Some("g7d4"), "e3d4", MoveClass::Great, &lines, line(Score::Cp(0), &["e8d7"]));
    let [Fact::TakesBack { piece: p, line: back }] = &f[..] else { panic!("{f:?}") };
    assert_eq!((piece(p), back.san[back.key].as_str()), (("bishop", "d4"), "exd4"));
    // Without the capture before it, taking the bishop wins it.
    let f = praise("4k3/8/8/8/3b4/4P3/8/3QK3 w - - 0 1", None, "e3d4", MoveClass::Great, &lines, line(Score::Cp(0), &["e8d7"]));
    let [Fact::WinsMaterial { piece: p, line, .. }] = &f[..] else { panic!("{f:?}") };
    assert_eq!((piece(p), line.san[line.key].as_str()), (("bishop", "d4"), "exd4"));
}

#[test]
fn a_sacrifice_without_a_proven_return() {
    // The rook is given up; nothing concrete comes back within the line: the evaluation tells it.
    let f = praise(
        "6k1/4pppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
        None,
        "d1d6",
        MoveClass::Brilliant,
        &[line(Score::Cp(150), &["d1d6", "e7d6"])],
        line(Score::Cp(-150), &["e7d6", "g1f1"]),
    );
    let [Fact::Sacrifice { piece: p, .. }, Fact::EvalSwing { played: Score::Cp(150), .. }] = &f[..] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("rook", "d6"));
}

#[test]
fn a_sacrifice_for_stalemate() {
    // Rg2+!: after Rxg2 White has no move left.
    let f = praise(
        "6r1/8/8/6R1/8/7p/5k1P/7K w - - 0 1",
        None,
        "g5g2",
        MoveClass::Brilliant,
        &[line(Score::Cp(0), &["g5g2", "g8g2"])],
        line(Score::Cp(0), &["g8g2"]),
    );
    let [Fact::Sacrifice { piece: p, .. }, Fact::Draws { how: "stalemate", line }] = &f[..] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("rook", "g2"));
    assert_eq!(line.san[line.key], "Rxg2");
}

#[test]
fn a_mating_move() {
    let f = praise("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1", None, "d1d8", MoveClass::Great, &[line(Score::Mate(1), &["d1d8"])], line(Score::Cp(0), &[]));
    let [Fact::Mates { moves: 1, back_rank: true, line }] = &f[..] else { panic!("{f:?}") };
    let line = line.as_ref().unwrap();
    assert_eq!(line.san[line.key], "Rd8#");
}

#[test]
fn a_long_mate_has_no_line() {
    // Mate in 18 is told by its length; a short mate the line does not play out has no line.
    let f = facts("6k1/5ppp/8/8/8/8/5PPP/6K1 w - - 0 1", "g1f1", MoveClass::Blunder, line(Score::Cp(0), &["g1h1"]), line(Score::Mate(18), &["g8f8", "f1e1"]));
    assert!(matches!(&f[..], [Fact::AllowsMate { moves: 18, line: None, .. }]), "{f:?}");
    let f = facts("6k1/5ppp/8/8/8/8/5PPP/6K1 w - - 0 1", "g1f1", MoveClass::Blunder, line(Score::Cp(0), &["g1h1"]), line(Score::Mate(3), &["g8f8"]));
    assert!(matches!(&f[..], [Fact::AllowsMate { moves: 3, line: None, .. }]), "{f:?}");
}

#[test]
fn the_exchange_is_the_net_material() {
    // Bxe4 takes a rook, Rxe4 takes the bishop back: two pawns on balance, the rook named.
    let f = facts(
        "6k1/5ppp/2b5/8/4R3/8/5PPP/4R1K1 b - - 0 1",
        "h7h6",
        MoveClass::Mistake,
        line(Score::Cp(200), &["c6e4", "e1e4"]),
        line(Score::Cp(0), &["e4e7"]),
    );
    let [Fact::MissedMaterial { amount, piece: p, .. }] = &f[..] else { panic!("{f:?}") };
    assert_eq!((*amount, piece(p)), (2, ("rook", "e4")));
}

#[test]
fn nothing_deep_in_the_line_counts() {
    // Checks all the way, but the knight falls only at the ninth half-move: too deep.
    let start = pos("7k/8/8/8/8/8/n7/1Q4K1 w - - 0 1");
    let pv: Vec<String> = ["b1b8", "h8h7", "b8b1", "h7h8", "b1b8", "h8h7", "b8b1", "h7h8", "b1a2"].iter().map(|s| s.to_string()).collect();
    let walk = Walk::new(&start, &pv, 21);
    assert_eq!(walk.moves.len(), 9);
    assert!(motifs::win(&walk, Color::White, &[], None).is_none());
    // Four half-moves earlier it counts.
    let walk = Walk::new(&start, &pv[4..], 21);
    assert!(motifs::win(&walk, Color::White, &[], None).is_some());
}

#[test]
fn a_sacrifice_taken_later_in_the_line() {
    // Qg6!: Black promotes, Bxc1 takes the new queen, Qxc1 takes the bishop: the bishop on e3
    // is what is given up.
    let f = praise(
        "8/8/k7/8/7Q/4B3/1qp5/7K w - - 0 1",
        None,
        "h4g4",
        MoveClass::Brilliant,
        &[line(Score::Cp(700), &["h4g4", "c2c1q", "e3c1", "b2c1"])],
        line(Score::Cp(-700), &["c2c1q", "e3c1", "b2c1"]),
    );
    let Some(Fact::Sacrifice { piece: p, line }) = f.first() else { panic!("{f:?}") };
    assert_eq!(piece(p), ("bishop", "e3"));
    assert_eq!(line.san[line.key], "Qxc1+");
}

#[test]
fn a_sacrifice_for_a_dead_draw() {
    // Rxg2! Kxg2: only the kings are left.
    let f = praise("8/8/8/8/4K3/8/6pR/5k2 w - - 0 1", None, "h2g2", MoveClass::Brilliant, &[line(Score::Cp(0), &["h2g2", "f1g2"])], line(Score::Cp(0), &["f1g2"]));
    assert!(matches!(&f[..], [Fact::Sacrifice { .. }, Fact::Draws { how: "material", .. }]), "{f:?}");
}

#[test]
fn the_trade_is_read_from_the_line() {
    // Bxe4 Rxe4: the rook for a bishop.
    let walk = Walk::new(&pos("6k1/5ppp/2b5/8/4R3/8/5PPP/4R1K1 b - - 0 1"), &["c6e4".to_string(), "e1e4".to_string()], 2);
    let (amount, trade) = walk.gain(Color::Black);
    assert_eq!(amount, 2);
    let trade = trade.unwrap();
    assert_eq!(trade.won.iter().map(piece).collect::<Vec<_>>(), [("rook", "e4")]);
    assert_eq!(trade.gave.iter().map(piece).collect::<Vec<_>>(), [("bishop", "e4")]);
    // Everything cancels: the queens (Nxd8 Bxd1), the pawns (Nxf7 Bxc2), and the knight on c6
    // against the knight that took it, which bxc6 takes at the end.
    let walk = Walk::new(
        &pos("r2qk2r/ppp2pp1/2nb1n1p/4p1N1/2B1P1b1/8/PPPP1PPP/RNBQK2R w KQkq - 0 7"),
        &["g5f7", "g4d1", "f7d8", "d1c2", "d8c6"].map(String::from),
        13,
    );
    assert_eq!(walk.gain(Color::White), (0, None));
}

/// The motif `motifs::win` names for `attacker` along `pv` from `fen`.
fn motif_of(fen: &str, pv: &[&str], attacker: Color) -> Option<Motif> {
    let walk = Walk::new(&pos(fen), &pv.iter().map(|s| s.to_string()).collect::<Vec<_>>(), 1);
    assert_eq!(walk.moves.len(), pv.len(), "{:?}", walk.san);
    motifs::win(&walk, attacker, &[], None).and_then(|w| w.motif)
}

#[test]
fn removing_the_defender() {
    // A game (9. Ng5): Nxc4 dxc4 lures the d3 pawn away from e4, and Nxe4 wins the pawn.
    let m = motif_of("r1bq1rk1/ppp2ppp/1b1p1n2/nP2p1N1/2B1P3/2PP4/P4PPP/RNBQ1RK1 b - - 2 9", &["a5c4", "d3c4", "h7h6", "g5f3", "f6e4"], Color::Black);
    let Some(Motif::RemovesDefender { defender, target, lured: true, .. }) = &m else { panic!("{m:?}") };
    assert_eq!((piece(defender), piece(target)), (("pawn", "d3"), ("pawn", "e4")));
    // Taking the defender itself: Bxf6 Kxf6 (an even trade), then Nxd5+ wins the pawn it held.
    let m = motif_of("8/8/4kn2/3p4/7B/2N5/8/4K3 w - - 0 1", &["h4f6", "e6f6", "c3d5"], Color::White);
    let Some(Motif::RemovesDefender { lured: false, .. }) = &m else { panic!("{m:?}") };
}

#[test]
fn a_quiet_move_that_threatens_a_double_attack() {
    // A game (10. d4): it threatens dxe5 against the queen on f6 and the bishop on d6;
    // after Qe6 Nxd6+ Qxd6 the pawn on e5 falls.
    let m = motif_of("r1b1k1nr/pppp1ppp/3b1q2/1P2p3/2N1P3/2P2N2/P2P1PPP/R1BQ1RK1 w kq - 3 10", &["d2d4", "f6e6", "c4d6", "e6d6", "f3e5"], Color::White);
    let Some(Motif::Threat { by, threat, targets }) = &m else { panic!("{m:?}") };
    assert_eq!((piece(by), threat.as_str()), (("pawn", "d2"), "dxe5"));
    assert_eq!(targets.len(), 2);
}

#[test]
fn a_trapped_piece() {
    // Lichess puzzle 01zU8 (CC0), after 19. Nce4: Nxe4 dxe4, then c4 attacks the bishop on b3,
    // whose only squares (a4, c4) lose it as well.
    let m = motif_of("6k1/3bnppp/p4n2/1pp5/4N3/1B1P1N2/PPP2PPP/6K1 b - - 1 19", &["f6e4", "d3e4", "c5c4", "b3c4", "b5c4"], Color::Black);
    let Some(Motif::Trapped { piece: p, by }) = &m else { panic!("{m:?}") };
    assert_eq!((piece(p), piece(by)), (("bishop", "b3"), ("pawn", "c4")));
    // Attacked along a line to its own king, the queen is pinned, not trapped (puzzle 00ZeT).
    let m = motif_of("1Q6/3kr3/2q4p/2p1pp1P/2Bb4/1P6/P6K/4R3 w - - 5 44", &["c4b5", "c6b5", "b8b5"], Color::White);
    assert!(!matches!(m, Some(Motif::Trapped { .. })), "{m:?}");
}

#[test]
fn a_pin_that_breaks() {
    // A game (15… O-O-O): the queen on g6 pins g2 and so keeps the bishop on h3 safe; once it
    // takes on e4 and is traded, gxh3 wins the bishop, at the eleventh half-move.
    let mut start = pos("r3k1nr/ppp2ppp/3p2q1/1P6/3QP3/2P1NN1b/P4PPP/R4RK1 b kq - 0 15");
    start.play_unchecked(parse(&start, "e8c8").unwrap());
    let pv: Vec<String> = ["d4a7", "g8f6", "a7a8", "c8d7", "a8b7", "g6e4", "b7c6", "e4c6", "b5c6", "d7c6", "g2h3", "h8e8"].map(String::from).to_vec();
    assert!(motifs::win(&Walk::new(&start, &pv, 31), Color::White, &[], None).is_none());
    let walk = Walk::with_limit(&start, &pv, 31, motifs::PIN_BREAKS_MAX);
    let w = motifs::pin_breaks(&walk, Color::White).expect("pin that breaks");
    assert_eq!((piece(&w.piece), w.capture, w.motif_at), (("bishop", "h3"), 10, Some(5)));
    let Some(Motif::PinBreaks { by, pinned, .. }) = &w.motif else { panic!() };
    assert_eq!((piece(by), piece(pinned)), (("queen", "g6"), ("pawn", "g2")));
}


#[test]
fn a_piece_given_for_one_of_another_kind_stays_in_the_trade() {
    // The Opera game after 9… b5: 10. Nxb5 Qb4+ 11. Qxb4 Bxb4+ 12. c3 cxb5 13. Bxb5+ Ke7 14. cxb4.
    // The queens cancel; the knight goes and the bishop on b4 comes back, so both are named.
    let mut p = Chess::default();
    for san in ["e4", "e5", "Nf3", "d6", "d4", "Bg4", "dxe5", "Bxf3", "Qxf3", "dxe5", "Bc4", "Nf6", "Qb3", "Qe7", "Nc3", "c6", "Bg5", "b5"] {
        let m = san.parse::<shakmaty::san::San>().unwrap().to_move(&p).unwrap();
        p.play_unchecked(m);
    }
    let pv: Vec<String> = ["c3b5", "e7b4", "b3b4", "f8b4", "c2c3", "c6b5", "c4b5", "e8e7", "c3b4", "a7a6"].map(String::from).to_vec();
    let walk = Walk::new(&p, &pv, 19);
    let (amount, trade) = walk.gain(Color::White);
    assert_eq!(amount, 2);
    let trade = trade.unwrap();
    let mut won: Vec<&str> = trade.won.iter().map(|w| w.piece).collect();
    won.sort();
    assert_eq!(won, ["bishop", "pawn", "pawn"]);
    assert_eq!(trade.gave.iter().map(|g| g.piece).collect::<Vec<_>>(), ["knight"]);
}

#[test]
fn a_discovered_check_is_against_the_king() {
    // Be7+ uncovers the rook on h1 against the king on h8; Bxc5 then wins the queen.
    let f = facts(
        "7k/8/8/2q5/7B/8/8/4K2R w - - 0 1",
        "e1d1",
        MoveClass::Miss,
        line(Score::Cp(900), &["h4e7", "h8g8", "e7c5"]),
        line(Score::Cp(0), &["h8g8"]),
    );
    let Fact::MissedMaterial { piece: p, motif, .. } = &f[0] else { panic!("{f:?}") };
    assert_eq!(piece(p), ("queen", "c5"));
    let Some(Motif::DiscoveredAttack { moved, by, target, check }) = motif else { panic!("{motif:?}") };
    assert_eq!((moved.piece, by.piece, piece(target), *check), ("bishop", "rook", ("king", "h8"), true));
}
