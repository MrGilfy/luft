//! The Motifs tab and the latest mistakes: the puzzle themes behind the user's Mistakes, Misses
//! and Blunders (the facts of the move explanations, counted as in the weak motifs of the puzzles: allowed and missed, once per move
//! and way), their rate over time, and positions to show as small boards.
//!
//! [`super::scan`] finds the mistakes of one analyzed game; [`motifs_tab`] and [`latest`] work on
//! what the scans found.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{GameFacts, MoveRef};
use crate::{game::Side, review::MoveClass};

/// The motifs shown with their own chart and boards.
pub const TOP_MOTIFS: usize = 5;
/// Positions shown per motif and way, and among the latest mistakes.
pub const BOARDS: usize = 5;
/// Rates go by quarter when the analyzed games span at least this many quarters, else by
/// blocks of [`BLOCK`] analyzed games.
const QUARTERS_MIN: usize = 3;
const BLOCK: usize = 20;

/// One of the user's Mistakes, Misses or Blunders, with what a board needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Mistake {
    pub ply: u32,
    pub class: MoveClass,
    /// The positions before and after the move (FEN).
    pub before: String,
    pub after: String,
    /// The move played and the opponent's move before it (UCI).
    pub played: String,
    pub previous: Option<String>,
    pub motifs: Vec<MotifHit>,
}

/// A motif behind a mistake, and the move that shows it: for an allowed motif the opponent's
/// reply that uses it, for a missed one the better move the user had.
#[derive(Clone, Debug, PartialEq)]
pub struct MotifHit {
    pub theme: &'static str,
    pub missed: bool,
    pub arrow: Option<String>,
}

/// A position from one of the user's games, as a small board.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Board {
    pub game: i64,
    /// The user's move; the review opens at it.
    pub ply: u32,
    pub played_at: i64,
    pub opponent: String,
    /// The user's color (the board's orientation).
    pub color: Side,
    pub class: MoveClass,
    pub fen: String,
    /// The move to highlight (the last move played on this board).
    pub last: Option<String>,
    /// The arrow: the opponent's reply that uses an allowed motif, or the better move missed.
    pub arrow: Option<String>,
    /// Whether the class badge goes on the last move's target square (the user's own move).
    pub badge: bool,
}

/// A rate period: a quarter, or a block of analyzed games.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Period {
    /// First and last game's time.
    pub from: i64,
    pub to: i64,
    pub games: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MotifSeries {
    pub theme: String,
    pub allowed: Vec<MoveRef>,
    pub missed: Vec<MoveRef>,
    /// Per 10 analyzed games, per period.
    pub allowed_rate: Vec<f64>,
    pub missed_rate: Vec<f64>,
    /// The last positions, newest first.
    pub allowed_boards: Vec<Board>,
    pub missed_boards: Vec<Board>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MotifCount {
    pub theme: String,
    pub allowed: Vec<MoveRef>,
    pub missed: Vec<MoveRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MotifsTab {
    /// Analyzed games behind the numbers.
    pub analyzed: u32,
    /// Quarters (`true`) or blocks of 20 analyzed games.
    pub by_quarter: bool,
    pub periods: Vec<Period>,
    /// The motifs behind most mistakes (allowed and missed together), most first.
    pub top: Vec<MotifSeries>,
    /// The others, most first.
    pub rest: Vec<MotifCount>,
}

fn quarter(ms: i64) -> i64 {
    let days = ms.div_euclid(86_400_000);
    // Civil date from days since 1970 (Howard Hinnant's algorithm), only the year and month.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    year * 4 + (month - 1) / 3
}

/// The analyzed games (oldest first) split into periods; returns the period of each game.
fn periods(analyzed: &[&GameFacts]) -> (bool, Vec<Period>, Vec<usize>) {
    let quarters: Vec<i64> = analyzed.iter().map(|g| quarter(g.played_at)).collect();
    let mut distinct = quarters.clone();
    distinct.dedup();
    let by_quarter = distinct.len() >= QUARTERS_MIN;
    let index: Vec<usize> = if by_quarter {
        quarters.iter().map(|q| distinct.iter().position(|d| d == q).unwrap_or(0)).collect()
    } else {
        // Blocks of 20; a short last block joins the one before.
        let blocks = (analyzed.len() / BLOCK).max(1);
        (0..analyzed.len()).map(|i| (i / BLOCK).min(blocks - 1)).collect()
    };
    let count = index.last().map_or(0, |i| i + 1);
    let list = (0..count)
        .map(|p| {
            let games: Vec<&&GameFacts> = analyzed.iter().zip(&index).filter(|(_, i)| **i == p).map(|(g, _)| g).collect();
            Period { from: games.first().map_or(0, |g| g.played_at), to: games.last().map_or(0, |g| g.played_at), games: games.len() as u32 }
        })
        .collect();
    (by_quarter, list, index)
}

fn board(g: &GameFacts, m: &Mistake, hit: Option<&MotifHit>) -> Board {
    let missed = hit.is_some_and(|h| h.missed);
    Board {
        game: g.id,
        ply: m.ply,
        played_at: g.played_at,
        opponent: g.opponent.clone(),
        color: g.color,
        class: m.class,
        // Missed: the position the user had, after the opponent's move. Otherwise after the
        // user's move.
        fen: if missed { m.before.clone() } else { m.after.clone() },
        last: if missed { m.previous.clone() } else { Some(m.played.clone()) },
        arrow: hit.and_then(|h| h.arrow.clone()),
        badge: !missed,
    }
}

/// One motif's occurrences in one way: (index of the game, the mistake, the hit).
type Hits<'a> = Vec<(usize, &'a Mistake, &'a MotifHit)>;

pub(super) fn motifs_tab(analyzed: &[&GameFacts]) -> MotifsTab {
    let (by_quarter, periods, period_of) = periods(analyzed);
    // Per theme and way: (game index, mistake) in game order.
    let mut by: BTreeMap<&'static str, [Hits; 2]> = BTreeMap::new();
    for (i, g) in analyzed.iter().enumerate() {
        for m in &g.scan.mistakes {
            for h in &m.motifs {
                by.entry(h.theme).or_default()[usize::from(h.missed)].push((i, m, h));
            }
        }
    }
    let mut ranked: Vec<(&'static str, [Hits; 2])> = by.into_iter().collect();
    ranked.sort_by(|a, b| (b.1[0].len() + b.1[1].len()).cmp(&(a.1[0].len() + a.1[1].len())).then(a.0.cmp(b.0)));

    let refs = |list: &[(usize, &Mistake, &MotifHit)]| -> Vec<MoveRef> { list.iter().map(|(i, m, _)| MoveRef { game: analyzed[*i].id, ply: m.ply }).collect() };
    let rate = |list: &[(usize, &Mistake, &MotifHit)]| -> Vec<f64> {
        periods
            .iter()
            .enumerate()
            .map(|(p, period)| list.iter().filter(|(i, _, _)| period_of[*i] == p).count() as f64 * 10.0 / f64::from(period.games.max(1)))
            .collect()
    };
    let boards = |list: &[(usize, &Mistake, &MotifHit)]| -> Vec<Board> {
        list.iter().rev().take(BOARDS).map(|(i, m, h)| board(analyzed[*i], m, Some(h))).collect()
    };
    let mut top = Vec::new();
    let mut rest = Vec::new();
    for (k, (theme, [allowed, missed])) in ranked.into_iter().enumerate() {
        if k < TOP_MOTIFS {
            top.push(MotifSeries {
                theme: theme.to_owned(),
                allowed: refs(&allowed),
                missed: refs(&missed),
                allowed_rate: rate(&allowed),
                missed_rate: rate(&missed),
                allowed_boards: boards(&allowed),
                missed_boards: boards(&missed),
            });
        } else {
            rest.push(MotifCount { theme: theme.to_owned(), allowed: refs(&allowed), missed: refs(&missed) });
        }
    }
    MotifsTab { analyzed: analyzed.len() as u32, by_quarter, periods, top, rest }
}

/// The latest Mistakes, Misses and Blunders as boards (newest first), and all of them.
pub(super) fn latest(analyzed: &[&GameFacts]) -> (Vec<Board>, Vec<MoveRef>) {
    let all: Vec<(&GameFacts, &Mistake)> = analyzed.iter().flat_map(|g| g.scan.mistakes.iter().map(move |m| (*g, m))).collect();
    let boards = all.iter().rev().take(BOARDS).map(|(g, m)| board(g, m, None)).collect();
    (boards, all.iter().map(|(g, m)| MoveRef { game: g.id, ply: m.ply }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{Outcome, Source, Termination},
        insights::{GameFacts, Scan, report},
    };

    fn game(id: i64, mistakes: Vec<Mistake>) -> GameFacts {
        GameFacts {
            id,
            played_at: id * 86_400_000,
            source: Source::Chesscom,
            time_class: None,
            base_s: None,
            increment_s: None,
            color: Side::White,
            outcome: Outcome::Loss,
            termination: Termination::Resignation,
            opening: None,
            opponent: format!("o{id}"),
            rating_before: None,
            rating_after: None,
            opponent_rating_before: None,
            vs_computer: false,
            analysis_id: Some(id),
            accuracy: Some(70.0),
            moves: Vec::new(),
            scan: Scan { mistakes, phases: [None; 3] },
        }
    }

    fn mistake(ply: u32, motifs: &[(&'static str, bool)]) -> Mistake {
        Mistake {
            ply,
            class: MoveClass::Blunder,
            before: format!("before {ply}"),
            after: format!("after {ply}"),
            played: "e2e4".into(),
            previous: Some("e7e5".into()),
            motifs: motifs.iter().map(|&(theme, missed)| MotifHit { theme, missed, arrow: Some(format!("{theme} arrow")) }).collect(),
        }
    }

    #[test]
    fn motifs_rank_rate_and_show_the_last_positions() {
        // 45 games within one quarter: blocks of 20 (the last 5 join the second block).
        let games: Vec<GameFacts> = (1..=45)
            .map(|id| match id {
                // Forks allowed in the first block only, missed later; one pin.
                1..=6 => game(id, vec![mistake(9, &[("fork", false)])]),
                30..=33 => game(id, vec![mistake(11, &[("fork", true), ("pin", false)]), mistake(21, &[])]),
                40 => game(id, vec![mistake(13, &[("skewer", false)])]),
                _ => game(id, Vec::new()),
            })
            .collect();
        let r = report(&games, 100 * 86_400_000);
        let m = &r.motifs;
        assert!(!m.by_quarter);
        assert_eq!(m.periods.iter().map(|p| p.games).collect::<Vec<_>>(), [20, 25]);
        assert_eq!(m.top.iter().map(|s| s.theme.as_str()).collect::<Vec<_>>(), ["fork", "pin", "skewer"]);
        let fork = &m.top[0];
        assert_eq!((fork.allowed.len(), fork.missed.len()), (6, 4));
        assert_eq!((fork.allowed_rate.clone(), fork.missed_rate.clone()), (vec![3.0, 0.0], vec![0.0, 1.6]));
        // Newest first, at most five; allowed shows the position after the move with its badge,
        // missed the one before it with the opponent's move highlighted.
        assert_eq!(fork.allowed_boards.iter().map(|b| b.game).collect::<Vec<_>>(), [6, 5, 4, 3, 2]);
        let (a, b) = (&fork.allowed_boards[0], &fork.missed_boards[0]);
        assert_eq!((a.fen.as_str(), a.last.as_deref(), a.badge), ("after 9", Some("e2e4"), true));
        assert_eq!((b.game, b.fen.as_str(), b.last.as_deref(), b.badge, b.arrow.as_deref()), (33, "before 11", Some("e7e5"), false, Some("fork arrow")));
        // The latest mistakes, with or without a motif.
        assert_eq!(r.overview.latest.iter().map(|b| (b.game, b.ply)).collect::<Vec<_>>(), [(40, 13), (33, 21), (33, 11), (32, 21), (32, 11)]);
        assert_eq!(r.overview.mistakes.len(), 6 + 8 + 1);
    }

    #[test]
    fn quarters_follow_the_calendar() {
        // 2026-01-01, 2026-03-31, 2026-04-01 and 2025-12-31 (UTC).
        assert_eq!(quarter(1_767_225_600_000), 2026 * 4);
        assert_eq!(quarter(1_774_915_200_000), 2026 * 4);
        assert_eq!(quarter(1_775_001_600_000), 2026 * 4 + 1);
        assert_eq!(quarter(1_767_139_200_000), 2025 * 4 + 3);
    }
}
