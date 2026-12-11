//! Tests against the real tables. They need the basics pack in a directory named by
//! `LUFT_SYZYGY_DIR` and are skipped without it (the tables are not in the repository).

use shakmaty::{CastlingMode, Chess, Color, Position, Role, Square, fen::Fen};

use super::drills::DRILLS;
use super::play::{self, Goal, Reached, Res};
use super::{Tablebase, tables};

fn tables() -> Option<Tablebase> {
    let Some(dir) = std::env::var_os("LUFT_SYZYGY_DIR") else {
        eprintln!("LUFT_SYZYGY_DIR not set: endgame table tests skipped");
        return None;
    };
    let tb = Tablebase::open([dir]);
    assert!(tb.files() > 0, "no tables in LUFT_SYZYGY_DIR");
    Some(tb)
}

fn pos(fen: &str) -> Chess {
    fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap()
}

#[test]
fn every_drill_starts_from_its_goals_result_and_reaches_it_in_time() {
    let Some(tb) = tables() else { return };
    for d in DRILLS {
        plays_out(&tb, d.id, &d.position().unwrap(), d.goal);
    }
}

/// Positions the scan finds play out like the built-in drills.
#[test]
fn positions_from_a_scan_play_out_as_drills() {
    let Some(tb) = tables() else { return };
    // Rook against pawn, the rook side to move and winning (as found in a game).
    for fen in ["R7/1K6/5k2/8/6p1/8/8/8 w - - 1 52", "5R2/8/4K3/8/8/6p1/6k1/8 w - - 4 57", "7R/8/8/5K2/8/6p1/8/6k1 w - - 8 59", "7R/8/8/8/5K2/8/6p1/6k1 w - - 0 60"] {
        let p = pos(fen);
        let goal = super::scan::goal_for(&p, tb.result(&p).unwrap()).unwrap();
        assert_eq!(goal, Goal::Win, "{fen}");
        plays_out(&tb, fen, &p, goal);
    }
}

/// Starts from the goal's result, and the tables' moves reach the goal within the limit against
/// three different defences.
fn plays_out(tb: &Tablebase, id: &str, p: &Chess, goal: Goal) {
    assert_eq!(tb.result(p).unwrap(), goal.res(), "{id}");
    let optimum = play::optimum(tb, p, goal).unwrap();
    assert_eq!(optimum.is_some(), goal != Goal::Draw, "{id}: optimum {optimum:?}");
    for seed in 0..3u64 {
        let user = p.turn();
        let mut q = p.clone();
        let mut user_moves = 0;
        let mut done = None;
        for _ in 0..200 {
            let m = if q.turn() == user { tb.best(&q).unwrap() } else { play::reply(tb, &q, seed).unwrap() };
            let Some(m) = m else { break };
            if q.turn() == user {
                user_moves += 1;
                assert!(!play::judge(tb, &q, &m).unwrap().mistake(), "{id}: the tables' move is no mistake");
            }
            q.play_unchecked(m);
            if let Some(r) = play::reached(tb, &q, &m, goal, user, user_moves).unwrap() {
                done = Some(r);
                break;
            }
        }
        let done = done.unwrap_or_else(|| panic!("{id}: goal not reached"));
        if let Some(limit) = play::limit(goal, optimum.unwrap_or(0)) {
            assert!(user_moves <= limit, "{id}: {user_moves} moves, limit {limit}");
        }
        match goal {
            Goal::Mate => assert_eq!(done, Reached::Mate, "{id}"),
            Goal::Win => assert!(matches!(done, Reached::Promoted | Reached::Captured | Reached::Mate), "{id}"),
            Goal::Draw => assert!(matches!(done, Reached::Held | Reached::DeadDraw), "{id}"),
        }
    }
}

#[test]
fn the_pack_has_every_table_the_drills_need() {
    let Some(_) = tables() else { return };
    let dir = std::env::var_os("LUFT_SYZYGY_DIR").unwrap();
    for f in tables::pack() {
        assert!(std::path::Path::new(&dir).join(f.name).exists(), "{} missing", f.name);
    }
}

#[test]
fn a_move_that_changes_the_result_is_a_mistake_with_a_better_move() {
    let Some(tb) = tables() else { return };
    // Holding the opposition: only Ke7 draws; Kd8 loses.
    let p = pos("4k3/8/8/4K3/4P3/8/8/8 b - - 0 1");
    let bad = p.legal_moves().into_iter().find(|m| m.to() == Square::D8).unwrap();
    let j = play::judge(&tb, &p, &bad).unwrap();
    assert!(j.mistake());
    assert_eq!((j.before, j.after), (Res::Draw, Res::Loss));
    assert_eq!(j.better.map(|m| m.to()), Some(Square::E7));
    // Pushing the pawn first throws the win away.
    let p = pos("8/8/8/4k3/8/8/3PK3/8 w - - 0 1");
    let push = p.legal_moves().into_iter().find(|m| m.role() == Role::Pawn).unwrap();
    assert_eq!(play::judge(&tb, &p, &push).unwrap().after, Res::Draw);
}

#[test]
fn stalemating_a_bare_king_is_a_mistake() {
    let Some(tb) = tables() else { return };
    // Qb6 would stalemate the king on a8.
    let p = pos("k7/8/2K5/8/8/8/1Q6/8 w - - 0 1");
    let stalemate = p.legal_moves().into_iter().find(|m| m.to() == Square::B6).unwrap();
    let j = play::judge(&tb, &p, &stalemate).unwrap();
    assert_eq!(j.after, Res::Draw);
    assert!(j.mistake());
}

#[test]
fn the_defender_resists_longest_and_the_attacker_sets_traps() {
    let Some(tb) = tables() else { return };
    // A bare king runs to the centre rather than to the edge.
    let p = pos("8/8/8/8/8/8/1Q6/K3k3 b - - 0 1");
    let m = play::reply(&tb, &p, 1).unwrap().unwrap();
    let mut q = p.clone();
    q.play_unchecked(m);
    let longest = p.legal_moves().into_iter().map(|r| { let mut x = p.clone(); x.play_unchecked(r); tb.dtz(&x).unwrap().abs() }).max().unwrap();
    assert_eq!(tb.dtz(&q).unwrap().abs(), longest);
    // In a drawn K+P v K the stronger side picks a drawing move that leaves losing replies.
    let p = pos("8/8/3k4/8/3K4/3P4/8/8 w - - 0 1");
    let m = play::reply(&tb, &p, 0).unwrap().unwrap();
    let mut q = p.clone();
    q.play_unchecked(m);
    assert_eq!(tb.result(&q).unwrap(), Res::Draw);
    let traps = q.legal_moves().into_iter().filter(|r| { let mut x = q.clone(); x.play_unchecked(*r); tb.result(&x).unwrap() == Res::Win }).count();
    assert!(traps > 0);
}

#[test]
fn a_promotion_is_to_a_queen_unless_that_stalemates() {
    let Some(tb) = tables() else { return };
    let p = pos("8/4P3/8/8/8/1k6/8/K7 w - - 0 1");
    let m = play::resolve(&tb, &p, Square::E7, Square::E8, None).unwrap().unwrap();
    assert_eq!(m.promotion(), Some(Role::Queen));
    // Here c8=Q stalemates the king on a7 (found with the tables); c8=R still wins.
    let p = pos("8/k1P5/8/K7/8/8/8/8 w - - 0 1");
    let m = play::resolve(&tb, &p, Square::C7, Square::C8, None).unwrap().unwrap();
    let mut q = p.clone();
    q.play_unchecked(m);
    assert!(!q.is_stalemate());
    assert_eq!(tb.result(&q).unwrap(), Res::Loss);
    assert_eq!(m.promotion(), Some(Role::Rook));
}

#[test]
fn the_basic_mates_take_no_longer_than_the_known_longest() {
    let Some(tb) = tables() else { return };
    // The tables' line ends in mate; the longest mates known: K+Q 10, K+R 16 moves.
    for (fen, max) in [("8/8/8/4k3/8/8/8/3QK3 w - - 0 1", 10), ("8/8/8/4k3/8/8/8/R3K3 w - - 0 1", 16)] {
        let p = pos(fen);
        let line = play::line(&tb, &p, Goal::Mate, Color::White, 60).unwrap();
        let mut q = p.clone();
        for m in &line {
            q.play_unchecked(*m);
        }
        assert!(q.is_checkmate(), "{fen}");
        assert!(line.len().div_ceil(2) <= max, "{fen}");
    }
}

#[test]
fn random_mates_are_won_long_enough_and_new_each_time() {
    let Some(tb) = tables() else { return };
    for d in DRILLS.iter().filter(|d| d.random.is_some()) {
        let min = d.random.unwrap();
        let template = d.position().unwrap();
        let material = |p: &Chess| (p.board().occupied().count(), p.board().queens().count(), p.board().rooks().count(), p.board().bishops().count(), p.board().knights().count());
        let mut colors = std::collections::HashSet::new();
        let mut boards = std::collections::HashSet::new();
        for seed in 0..8u64 {
            let p = super::drills::random_position(&tb, d, min, seed).unwrap();
            assert_ne!(p.board(), template.board(), "{}: not the fallback", d.id);
            assert_eq!(material(&p), material(&template), "{}", d.id);
            assert_eq!(tb.result(&p).unwrap(), Res::Win, "{}", d.id);
            let optimum = play::optimum(&tb, &p, Goal::Mate).unwrap().unwrap();
            assert!(optimum >= min, "{}: {optimum} < {min}", d.id);
            colors.insert(p.turn());
            boards.insert(p.board().clone());
        }
        assert_eq!(colors.len(), 2, "{}: both colors", d.id);
        assert!(boards.len() >= 7, "{}: new positions", d.id);
    }
}

#[test]
fn saavedra_wins_only_with_the_rook_promotion() {
    let Some(tb) = tables() else { return };
    let q = DRILLS.iter().find(|d| d.id == "saavedra").unwrap().position().unwrap();
    let promote = |role| play::resolve(&tb, &q, Square::C7, Square::C8, Some(role)).unwrap().unwrap();
    for role in [Role::Queen, Role::Bishop, Role::Knight] {
        assert!(play::judge(&tb, &q, &promote(role)).unwrap().mistake(), "c8={role:?} does not win");
    }
    let m = promote(Role::Rook);
    assert!(!play::judge(&tb, &q, &m).unwrap().mistake(), "c8=R wins");
    let mut after = q.clone();
    after.play_unchecked(m);
    assert_eq!(play::reached(&tb, &after, &m, Goal::Win, Color::White, 1).unwrap(), Some(Reached::Promoted));
    // The tables' own move is the rook promotion, so the arrow shows it.
    assert_eq!(tb.best(&q).unwrap(), Some(m));
}
