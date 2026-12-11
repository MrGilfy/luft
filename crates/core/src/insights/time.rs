//! The Time tab: thinking time per move by phase, time trouble, and how often a move is a
//! mistake by the clock left and by the time spent on it.
//!
//! Clocks are the user's own clock after each of their moves (the PGN's `%clk`, increment
//! already added). The time spent on a move is the clock before it (after the previous own
//! move, or the base for the first) plus the increment minus the clock after it. Daily games
//! and games without a clock are left out.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{GameFacts, Group, is_open, wilson};
use crate::{
    game::{Outcome, Termination, TimeClass},
    review::{MoveClass, Phase},
};

/// Time trouble: under this share of the estimated total time, base + 40 × increment (as
/// Lichess estimates a game's length; at 10+0 it is 60 s). Owner's decision, 2026-12-03.
pub const TROUBLE_SHARE: f64 = 0.1;
/// Expected points at the last own move that count as "a better position" when lost on time.
const BETTER_EP: f64 = 0.6;
/// A time control is described by phase only with this many games that have phases.
const CONTROL_MIN: usize = 5;

/// One of the user's moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserMove {
    /// 1 = the first half-move of the game.
    pub ply: u32,
    /// The user's clock after the move, in ms.
    pub clock_ms: Option<i64>,
    /// From the current analysis.
    pub class: Option<MoveClass>,
    pub phase: Option<Phase>,
    /// Expected points of the user before (with the best move) and after the move, 0..1.
    pub ep_before: Option<f64>,
    pub ep_after: Option<f64>,
}

/// A move, for the click-through (the review opens at it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct MoveRef {
    pub game: i64,
    pub ply: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimeTab {
    /// Games with a clock (no daily games).
    pub timed: u32,
    /// Time per move by phase, per time control (most played first).
    pub controls: Vec<ControlTime>,
    /// Games in which the clock fell under the time trouble line, and the other timed games.
    pub trouble: Group,
    pub calm: Group,
    pub lost_on_time: Vec<i64>,
    /// Lost on time with expected points of at least 0.6 after the last own move (analyzed).
    pub lost_on_time_better: Vec<i64>,
    /// How many of the games lost on time are analyzed (the "better" count rests on them).
    pub lost_on_time_analyzed: u32,
    /// Mistake, Miss or Blunder by clock left before the move: ≥ 50 %, 25–50 %, 10–25 %, < 10 %.
    pub by_clock: Vec<Bucket>,
    /// The same by time spent: < 2 s, 2–5 s, 5–15 s, 15–60 s, > 60 s.
    pub by_move_time: Vec<Bucket>,
    /// Analyzed own moves with a clock in an open position, behind the buckets (book and forced
    /// moves left out), and those left out because the position was already decided.
    pub analyzed_moves: u32,
    pub decided_moves: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ControlTime {
    pub base_s: u32,
    pub increment_s: u32,
    /// Timed games of this control, and those with phases (analyzed).
    pub games: u32,
    pub analyzed: u32,
    pub phases: Vec<PhaseTime>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PhaseTime {
    pub phase: Phase,
    pub moves: u32,
    /// Time spent per move: the quartiles, in ms.
    pub q1_ms: i64,
    pub median_ms: i64,
    pub q3_ms: i64,
    /// Median clock left when the phase starts (before the first own move in it), and the games
    /// that reached it.
    pub left_at_start_ms: i64,
    pub games: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bucket {
    pub key: &'static str,
    pub moves: u32,
    /// Mistake, Miss or Blunder in this bucket.
    pub bad: Vec<MoveRef>,
    pub rate: f64,
    pub low: f64,
    pub high: f64,
}

/// One own move with what the clock says about it.
struct Timed<'a> {
    m: &'a UserMove,
    /// Clock before the move, and its share of the estimated total time.
    before_ms: i64,
    share: f64,
    used_ms: i64,
}

/// The game's clock, if it has one: base and increment in ms, and the estimated total.
fn clock(g: &GameFacts) -> Option<(i64, i64, i64)> {
    if g.time_class == Some(TimeClass::Daily) {
        return None;
    }
    let base = i64::from(g.base_s?) * 1000;
    let inc = i64::from(g.increment_s.unwrap_or(0)) * 1000;
    (base > 0 && g.moves.iter().any(|m| m.clock_ms.is_some())).then_some((base, inc, base + 40 * inc))
}

fn timed_moves(g: &GameFacts, base: i64, inc: i64, total: i64) -> Vec<Timed<'_>> {
    let mut before = base;
    let mut out = Vec::with_capacity(g.moves.len());
    for m in &g.moves {
        let Some(after) = m.clock_ms else { continue };
        out.push(Timed { m, before_ms: before, share: before as f64 / total as f64, used_ms: (before + inc - after).max(0) });
        before = after;
    }
    out
}

/// A timed game: its facts, its timed own moves and its estimated total time in ms.
type TimedGame<'a> = (&'a GameFacts, Vec<Timed<'a>>, i64);

/// Linear-interpolated quantile of sorted values.
fn quantile(sorted: &[i64], q: f64) -> i64 {
    if sorted.is_empty() {
        return 0;
    }
    let pos = q * (sorted.len() - 1) as f64;
    let (i, frac) = (pos.floor() as usize, pos.fract());
    let next = sorted[(i + 1).min(sorted.len() - 1)];
    (sorted[i] as f64 + (next - sorted[i]) as f64 * frac).round() as i64
}

pub(super) fn time_tab(games: &[&GameFacts]) -> TimeTab {
    let mut timed_games: Vec<TimedGame<'_>> = Vec::new();
    for g in games.iter().copied() {
        if let Some((base, inc, total)) = clock(g) {
            timed_games.push((g, timed_moves(g, base, inc, total), total));
        }
    }

    // Time trouble.
    let (mut trouble, mut calm) = (Vec::new(), Vec::new());
    for (g, _, total) in &timed_games {
        if g.moves.iter().any(|m| m.clock_ms.is_some_and(|c| (c as f64) < *total as f64 * TROUBLE_SHARE)) {
            trouble.push(*g);
        } else {
            calm.push(*g);
        }
    }
    let lost_on_time: Vec<&GameFacts> =
        timed_games.iter().map(|t| t.0).filter(|g| g.outcome == Outcome::Loss && g.termination == Termination::Timeout).collect();
    let analyzed_losses: Vec<&GameFacts> = lost_on_time.iter().copied().filter(|g| g.analysis_id.is_some()).collect();
    let better = analyzed_losses
        .iter()
        .filter(|g| g.moves.iter().rev().find_map(|m| m.ep_after).is_some_and(|ep| ep >= BETTER_EP))
        .map(|g| g.id)
        .collect();

    // Time per move by phase, per control.
    let mut by_control: BTreeMap<(u32, u32), Vec<&TimedGame<'_>>> = BTreeMap::new();
    for t in &timed_games {
        by_control.entry((t.0.base_s.unwrap_or(0), t.0.increment_s.unwrap_or(0))).or_default().push(t);
    }
    let mut controls: Vec<ControlTime> = by_control
        .into_iter()
        .map(|((base_s, increment_s), list)| {
            let with_phases: Vec<_> = list.iter().filter(|t| t.1.iter().any(|m| m.m.phase.is_some())).collect();
            let phases = if with_phases.len() >= CONTROL_MIN {
                [Phase::Opening, Phase::Middlegame, Phase::Endgame]
                    .into_iter()
                    .filter_map(|phase| {
                        let mut used: Vec<i64> = Vec::new();
                        let mut starts: Vec<i64> = Vec::new();
                        for t in &with_phases {
                            let in_phase: Vec<&Timed<'_>> = t.1.iter().filter(|m| m.m.phase == Some(phase)).collect();
                            if let Some(first) = in_phase.first() {
                                starts.push(first.before_ms);
                            }
                            used.extend(in_phase.iter().map(|m| m.used_ms));
                        }
                        if used.is_empty() {
                            return None;
                        }
                        used.sort_unstable();
                        starts.sort_unstable();
                        Some(PhaseTime {
                            phase,
                            moves: used.len() as u32,
                            q1_ms: quantile(&used, 0.25),
                            median_ms: quantile(&used, 0.5),
                            q3_ms: quantile(&used, 0.75),
                            left_at_start_ms: quantile(&starts, 0.5),
                            games: starts.len() as u32,
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            ControlTime { base_s, increment_s, games: list.len() as u32, analyzed: with_phases.len() as u32, phases }
        })
        .collect();
    controls.sort_by(|a, b| b.games.cmp(&a.games).then(a.base_s.cmp(&b.base_s)));

    // Mistakes by clock and by move time: analyzed decisions in open positions only (book and
    // forced left out).
    let (decisions, decided): (Vec<(i64, &Timed<'_>)>, Vec<_>) = timed_games
        .iter()
        .flat_map(|t| t.1.iter().map(move |m| (t.0.id, m)))
        .filter(|(_, m)| m.m.class.is_some_and(|c| !matches!(c, MoveClass::Book | MoveClass::Forced)))
        .partition(|(_, m)| is_open(m.m.ep_before));
    let is_bad = |m: &Timed<'_>| matches!(m.m.class, Some(MoveClass::Mistake | MoveClass::Miss | MoveClass::Blunder));
    let make = |key: &'static str, keep: &dyn Fn(&Timed<'_>) -> bool| {
        let inside: Vec<&(i64, &Timed<'_>)> = decisions.iter().filter(|(_, m)| keep(m)).collect();
        let bad: Vec<MoveRef> = inside.iter().filter(|(_, m)| is_bad(m)).map(|(id, m)| MoveRef { game: *id, ply: m.m.ply }).collect();
        let n = inside.len() as u32;
        let rate = if n > 0 { bad.len() as f64 / f64::from(n) } else { 0.0 };
        let (low, high) = wilson(rate, n);
        Bucket { key, moves: n, bad, rate, low, high }
    };
    let by_clock = vec![
        make("50+", &|m| m.share >= 0.5),
        make("25-50", &|m| (0.25..0.5).contains(&m.share)),
        make("10-25", &|m| (0.1..0.25).contains(&m.share)),
        make("0-10", &|m| m.share < 0.1),
    ];
    let by_move_time = vec![
        make("0-2", &|m| m.used_ms < 2_000),
        make("2-5", &|m| (2_000..5_000).contains(&m.used_ms)),
        make("5-15", &|m| (5_000..15_000).contains(&m.used_ms)),
        make("15-60", &|m| (15_000..60_000).contains(&m.used_ms)),
        make("60+", &|m| m.used_ms >= 60_000),
    ];

    TimeTab {
        timed: timed_games.len() as u32,
        controls,
        trouble: Group::of("trouble", &trouble),
        calm: Group::of("calm", &calm),
        lost_on_time: lost_on_time.iter().map(|g| g.id).collect(),
        lost_on_time_better: better,
        lost_on_time_analyzed: analyzed_losses.len() as u32,
        by_clock,
        by_move_time,
        analyzed_moves: decisions.len() as u32,
        decided_moves: decided.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{Side, Source},
        insights::{OPEN_EP, report},
    };

    /// A 10+0 game: the user's clock after each move (seconds), with a class and a phase.
    fn game(id: i64, clocks: &[(i64, MoveClass, Phase)], outcome: Outcome, termination: Termination) -> GameFacts {
        GameFacts {
            id,
            played_at: id,
            source: Source::Chesscom,
            time_class: Some(TimeClass::Rapid),
            base_s: Some(600),
            increment_s: Some(0),
            color: Side::White,
            outcome,
            termination,
            opening: None,
            opponent: "x".into(),
            rating_before: None,
            rating_after: None,
            opponent_rating_before: None,
            vs_computer: false,
            analysis_id: Some(id),
            accuracy: Some(80.0),
            scan: Default::default(),
            moves: clocks
                .iter()
                .enumerate()
                .map(|(i, (s, class, phase))| UserMove {
                    ply: 2 * i as u32 + 1,
                    clock_ms: Some(s * 1000),
                    class: Some(*class),
                    phase: Some(*phase),
                    ep_before: Some(0.5),
                    ep_after: Some(0.7),
                })
                .collect(),
        }
    }

    #[test]
    fn time_spent_trouble_and_mistakes_by_clock() {
        use MoveClass::*;
        use Phase::*;
        // 600 → 590 (10 s), 590 → 300 (290 s), 300 → 50 (250 s, now under 60 s: trouble), 50 → 49 (1 s).
        let hurried = game(1, &[(590, Book, Opening), (300, Best, Middlegame), (50, Mistake, Middlegame), (49, Blunder, Endgame)], Outcome::Loss, Termination::Timeout);
        let calm = game(2, &[(598, Book, Opening), (590, Good, Opening), (580, Best, Middlegame), (570, Best, Endgame)], Outcome::Win, Termination::Resignation);
        let mut daily = game(3, &[(500, Blunder, Opening)], Outcome::Loss, Termination::Timeout);
        daily.time_class = Some(TimeClass::Daily);
        let t = report(&[hurried, calm, daily], 10).time;

        assert_eq!(t.timed, 2, "the daily game has no clock that counts");
        assert_eq!((t.trouble.ids.clone(), t.calm.ids.clone()), (vec![1], vec![2]));
        assert_eq!((t.lost_on_time.clone(), t.lost_on_time_better.clone(), t.lost_on_time_analyzed), (vec![1], vec![1], 1));

        // Book moves are not decisions: 6 moves count.
        assert_eq!(t.analyzed_moves, 6);
        let low = t.by_clock.iter().find(|b| b.key == "0-10").unwrap();
        assert_eq!((low.moves, low.bad.clone()), (1, vec![MoveRef { game: 1, ply: 7 }]), "the blunder with 50 s of 600 left");
        let half = t.by_clock.iter().find(|b| b.key == "50+").unwrap();
        assert_eq!((half.moves, half.bad.len()), (5, 1), "the mistake started with 300 s, exactly half of 600");
        assert_eq!(t.by_clock.iter().find(|b| b.key == "25-50").unwrap().moves, 0);
        let fast = t.by_move_time.iter().find(|b| b.key == "0-2").unwrap();
        assert_eq!((fast.moves, fast.bad.len()), (1, 1));
        let long = t.by_move_time.iter().find(|b| b.key == "60+").unwrap();
        assert_eq!((long.moves, long.bad.len()), (2, 1));
    }

    #[test]
    fn mistakes_count_only_in_open_positions() {
        use MoveClass::*;
        use Phase::*;
        let mut g = game(1, &[(590, Best, Opening), (500, Mistake, Middlegame), (100, Good, Endgame), (40, Best, Endgame)], Outcome::Loss, Termination::Checkmate);
        // Already lost before the third move, already won before the fourth, open exactly at the limit (excluded).
        g.moves[2].ep_before = Some(0.04);
        g.moves[3].ep_before = Some(0.97);
        g.moves[0].ep_before = Some(OPEN_EP.1);
        let t = report(&[g], 10).time;
        assert_eq!((t.analyzed_moves, t.decided_moves), (1, 3));
        let half = t.by_clock.iter().find(|b| b.key == "50+").unwrap();
        assert_eq!((half.moves, half.bad.len()), (1, 1));
        assert_eq!(t.by_clock.iter().find(|b| b.key == "0-10").unwrap().moves, 0, "the won position under 60 s is left out");
    }

    #[test]
    fn time_per_move_by_phase_needs_five_games_of_a_control() {
        use MoveClass::*;
        use Phase::*;
        let games: Vec<GameFacts> =
            (1..=5).map(|i| game(i, &[(590, Book, Opening), (560, Best, Middlegame), (500, Best, Middlegame), (480, Best, Endgame)], Outcome::Draw, Termination::Agreement)).collect();
        let t = report(&games, 10).time;
        let [c] = &t.controls[..] else { panic!("{:?}", t.controls) };
        assert_eq!((c.base_s, c.increment_s, c.games, c.analyzed), (600, 0, 5, 5));
        let middlegame = c.phases.iter().find(|p| p.phase == Middlegame).unwrap();
        assert_eq!((middlegame.moves, middlegame.q1_ms, middlegame.median_ms, middlegame.q3_ms), (10, 30_000, 45_000, 60_000));
        assert_eq!((middlegame.left_at_start_ms, middlegame.games), (590_000, 5));
        let fewer = report(&games[..4], 10).time;
        assert!(fewer.controls[0].phases.is_empty());
    }
}
