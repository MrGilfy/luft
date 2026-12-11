//! Findings: the comparisons a sentence may state, and the overview's three biggest issues.
//!
//! A comparison counts only with enough on both sides (10 games, or 30 moves) and 95 % ranges
//! that do not overlap. The UI words them; here only the numbers.
//! Issues: at most one per area, the strongest by how far apart the two sides are (a z value),
//! the top three.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    COMPARE_MIN, GameFacts, Mean, MoveRef, Report, Tally, opening_parts,
    motifs::MotifsTab,
    time::{Bucket, TimeTab},
    wilson,
};
use crate::{game::Side, review::Phase};

/// Moves a share needs before it is compared.
pub const MOVES_MIN: u32 = 30;
/// Motif occurrences (all motifs and ways together) before one is called the main one.
const MOTIF_EVENTS_MIN: u32 = 20;
/// Issues on the overview.
const ISSUES: usize = 3;

/// A share of moves (or of motif occurrences) with its 95 % range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Share {
    pub k: u32,
    pub n: u32,
    pub rate: f64,
    pub low: f64,
    pub high: f64,
}

impl Share {
    fn of(k: u32, n: u32) -> Self {
        let rate = if n > 0 { f64::from(k) / f64::from(n) } else { 0.0 };
        let (low, high) = wilson(rate, n);
        Share { k, n, rate, low, high }
    }

    fn from_bucket(b: &Bucket) -> Self {
        Share { k: b.bad.len() as u32, n: b.moves, rate: b.rate, low: b.low, high: b.high }
    }
}

/// A family with its results, for the Openings finding.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FamilyScore {
    pub family: String,
    pub color: Side,
    pub tally: Tally,
    pub ids: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Finding {
    /// Accuracy: one phase clearly below another.
    Phase { low: Phase, high: Phase, low_mean: Mean, high_mean: Mean, ids: Vec<i64> },
    /// Mistakes with under 10 % of the clock against half the clock or more. `line_ms`: the
    /// 10 % as a time when all games here have the same clock.
    Clock { low: Share, high: Share, line_ms: Option<i64>, moves: Vec<MoveRef> },
    /// Mistakes after under 2 s against 5 to 15 s.
    Fast { fast: Share, calm: Share, moves: Vec<MoveRef> },
    /// One color scores clearly lower.
    Color { low: Side, low_tally: Tally, high_tally: Tally, ids: Vec<i64> },
    /// A family scores clearly lower than the user's other games with that color.
    Opening { family: FamilyScore, rest: Tally },
    /// The strongest and the weakest opening (10+ games each), clearly apart.
    Openings { best: FamilyScore, worst: FamilyScore },
    /// A motif and way behind clearly more mistakes than any other.
    Motif { theme: String, missed: bool, share: Share, games: u32, analyzed: u32, next_theme: String, next_missed: bool, next: Share, moves: Vec<MoveRef> },
}

/// The top motif's allowed rate, first half of the analyzed games against the second.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MotifTrend {
    pub theme: String,
    /// Per 10 games.
    pub early: f64,
    pub late: f64,
    pub early_games: u32,
    pub late_games: u32,
    /// The two rates' 95 % ranges do not overlap.
    pub clear: bool,
}

/// One finding per tab, where the numbers carry one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Findings {
    pub accuracy: Option<Finding>,
    pub results: Option<Finding>,
    pub openings: Option<Finding>,
    pub time: Option<Finding>,
    pub motifs: Option<MotifTrend>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    /// The tab it belongs to: accuracy, time, results, openings, motifs.
    pub area: &'static str,
    /// How far apart the two sides are (difference over its standard error).
    pub z: f64,
    pub finding: Finding,
}

fn z_means(a: &Mean, b: &Mean) -> f64 {
    let se = |m: &Mean| (m.high - m.mean) / 1.96;
    (a.mean - b.mean).abs() / (se(a).powi(2) + se(b).powi(2)).sqrt().max(1e-9)
}

fn z_shares(a: f64, n1: u32, b: f64, n2: u32) -> f64 {
    let v = a * (1.0 - a) / f64::from(n1.max(1)) + b * (1.0 - b) / f64::from(n2.max(1));
    (a - b).abs() / v.sqrt().max(1e-9)
}

/// Two phases' accuracies, clearly apart, lower first.
fn phase_gap(r: &Report, a: Phase, b: Phase) -> Option<(Finding, f64)> {
    let get = |p: Phase| r.accuracy.phases.iter().find(|x| x.phase == p).and_then(|x| x.mean.map(|m| (m, x.ids.clone())));
    let ((ma, ia), (mb, ib)) = (get(a)?, get(b)?);
    if ma.n < COMPARE_MIN || mb.n < COMPARE_MIN || !ma.apart(&mb) {
        return None;
    }
    let z = z_means(&ma, &mb);
    let (low, high, low_mean, high_mean, ids) = if ma.mean < mb.mean { (a, b, ma, mb, ia) } else { (b, a, mb, ma, ib) };
    Some((Finding::Phase { low, high, low_mean, high_mean, ids }, z))
}

/// The lowest against the highest phase with enough games.
fn accuracy_finding(r: &Report) -> Option<Finding> {
    let ok: Vec<(Phase, Mean)> = r.accuracy.phases.iter().filter_map(|p| p.mean.filter(|m| m.n >= COMPARE_MIN).map(|m| (p.phase, m))).collect();
    let low = ok.iter().min_by(|a, b| a.1.mean.total_cmp(&b.1.mean))?;
    let high = ok.iter().max_by(|a, b| a.1.mean.total_cmp(&b.1.mean))?;
    if low.0 == high.0 {
        return None;
    }
    phase_gap(r, low.0, high.0).map(|(f, _)| f)
}

fn bucket<'a>(list: &'a [Bucket], key: &str) -> Option<&'a Bucket> {
    list.iter().find(|b| b.key == key)
}

/// The first share's rate clearly above the second's, both with enough moves.
fn worse(a: &Bucket, b: &Bucket) -> Option<f64> {
    let (sa, sb) = (Share::from_bucket(a), Share::from_bucket(b));
    (sa.n >= MOVES_MIN && sb.n >= MOVES_MIN && sa.low > sb.high).then(|| z_shares(sa.rate, sa.n, sb.rate, sb.n))
}

fn clock_finding(t: &TimeTab) -> Option<(Finding, f64)> {
    let (low, high) = (bucket(&t.by_clock, "0-10")?, bucket(&t.by_clock, "50+")?);
    let z = worse(low, high)?;
    let line_ms = match &t.controls[..] {
        [c] => Some(i64::from(c.base_s + 40 * c.increment_s) * 100),
        _ => None,
    };
    Some((Finding::Clock { low: Share::from_bucket(low), high: Share::from_bucket(high), line_ms, moves: low.bad.clone() }, z))
}

fn fast_finding(t: &TimeTab) -> Option<(Finding, f64)> {
    let (fast, calm) = (bucket(&t.by_move_time, "0-2")?, bucket(&t.by_move_time, "5-15")?);
    let z = worse(fast, calm)?;
    Some((Finding::Fast { fast: Share::from_bucket(fast), calm: Share::from_bucket(calm), moves: fast.bad.clone() }, z))
}

fn color_finding(r: &Report) -> Option<(Finding, f64)> {
    let [w, b] = &r.results.colors[..] else { return None };
    let (tw, tb) = (w.tally, b.tally);
    if tw.games() < COMPARE_MIN || tb.games() < COMPARE_MIN || !(tw.high < tb.low || tb.high < tw.low) {
        return None;
    }
    let z = z_shares(tw.score, tw.games(), tb.score, tb.games());
    let (low, low_tally, high_tally, ids) = if tw.score < tb.score { (Side::White, tw, tb, w.ids.clone()) } else { (Side::Black, tb, tw, b.ids.clone()) };
    Some((Finding::Color { low, low_tally, high_tally, ids }, z))
}

/// Every named family per color with its games.
fn families(games: &[&GameFacts]) -> Vec<FamilyScore> {
    let mut by: BTreeMap<(&'static str, String), Vec<&GameFacts>> = BTreeMap::new();
    for g in games {
        let Some(name) = g.opening.as_deref() else { continue };
        by.entry((g.color.id(), opening_parts(name).0.to_owned())).or_default().push(g);
    }
    by.into_values()
        .map(|list| FamilyScore {
            family: list[0].opening.as_deref().map_or("", |n| opening_parts(n).0).to_owned(),
            color: list[0].color,
            tally: Tally::of(list.iter().copied()),
            ids: list.iter().map(|g| g.id).collect(),
        })
        .collect()
}

/// A family clearly below the user's other games with its color; the strongest such case.
fn opening_issue(games: &[&GameFacts], families: &[FamilyScore]) -> Option<(Finding, f64)> {
    families
        .iter()
        .filter(|f| f.tally.games() >= COMPARE_MIN)
        .filter_map(|f| {
            let rest = Tally::of(games.iter().copied().filter(|g| g.color == f.color && !f.ids.contains(&g.id)));
            (rest.games() >= COMPARE_MIN && f.tally.high < rest.low)
                .then(|| (Finding::Opening { family: f.clone(), rest }, z_shares(f.tally.score, f.tally.games(), rest.score, rest.games())))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn openings_finding(families: &[FamilyScore]) -> Option<Finding> {
    let ok: Vec<&FamilyScore> = families.iter().filter(|f| f.tally.games() >= COMPARE_MIN).collect();
    let best = ok.iter().max_by(|a, b| a.tally.score.total_cmp(&b.tally.score))?;
    let worst = ok.iter().min_by(|a, b| a.tally.score.total_cmp(&b.tally.score))?;
    (worst.tally.high < best.tally.low).then(|| Finding::Openings { best: (*best).clone(), worst: (*worst).clone() })
}

/// The motif and way behind clearly more mistakes than the next one.
fn motif_issue(m: &MotifsTab, analyzed: &[&GameFacts]) -> Option<(Finding, f64)> {
    let mut ways: Vec<(&str, bool, &Vec<MoveRef>)> = Vec::new();
    for s in &m.top {
        ways.push((&s.theme, false, &s.allowed));
        ways.push((&s.theme, true, &s.missed));
    }
    for s in &m.rest {
        ways.push((&s.theme, false, &s.allowed));
        ways.push((&s.theme, true, &s.missed));
    }
    let total: u32 = ways.iter().map(|w| w.2.len() as u32).sum();
    if total < MOTIF_EVENTS_MIN {
        return None;
    }
    ways.sort_by(|a, b| b.2.len().cmp(&a.2.len()).then(a.0.cmp(b.0)).then(a.1.cmp(&b.1)));
    let [first, second, ..] = &ways[..] else { return None };
    let (a, b) = (Share::of(first.2.len() as u32, total), Share::of(second.2.len() as u32, total));
    if a.low <= b.high {
        return None;
    }
    let mut games: Vec<i64> = first.2.iter().map(|r| r.game).collect();
    games.sort_unstable();
    games.dedup();
    let z = z_shares(a.rate, total, b.rate, total);
    Some((
        Finding::Motif {
            theme: first.0.to_owned(),
            missed: first.1,
            share: a,
            games: games.len() as u32,
            analyzed: analyzed.len() as u32,
            next_theme: second.0.to_owned(),
            next_missed: second.1,
            next: b,
            moves: first.2.clone(),
        },
        z,
    ))
}

/// The top motif, allowed: first half of the analyzed games against the second (rates per 10
/// games with Poisson ranges).
fn motif_trend(m: &MotifsTab, analyzed: &[&GameFacts]) -> Option<MotifTrend> {
    let top = m.top.first()?;
    let half = analyzed.len() / 2;
    let (early_ids, late_ids) = analyzed.split_at(half);
    let count = |ids: &[&GameFacts]| top.allowed.iter().filter(|r| ids.iter().any(|g| g.id == r.game)).count() as f64;
    let (e, l) = (early_ids.len() as f64, late_ids.len() as f64);
    if e == 0.0 || l == 0.0 {
        return None;
    }
    let (ce, cl) = (count(early_ids), count(late_ids));
    let (re, rl) = (ce / e, cl / l);
    let range = |c: f64, n: f64| 1.96 * c.max(1.0).sqrt() / n;
    let enough = early_ids.len() as u32 >= COMPARE_MIN && late_ids.len() as u32 >= COMPARE_MIN;
    let clear = enough && (rl + range(cl, l) < re - range(ce, e) || re + range(ce, e) < rl - range(cl, l));
    Some(MotifTrend {
        theme: top.theme.clone(),
        early: re * 10.0,
        late: rl * 10.0,
        early_games: early_ids.len() as u32,
        late_games: late_ids.len() as u32,
        clear,
    })
}

/// The tab findings and the overview's issues of a report built from `games` (oldest first)
/// and their `analyzed` part.
pub(super) fn findings(r: &Report, games: &[&GameFacts], analyzed: &[&GameFacts]) -> (Findings, Vec<Issue>) {
    let fams = families(games);
    let findings = Findings {
        accuracy: accuracy_finding(r),
        results: color_finding(r).map(|f| f.0),
        openings: openings_finding(&fams),
        time: clock_finding(&r.time).map(|f| f.0),
        motifs: motif_trend(&r.motifs, analyzed),
    };

    // Candidates; the opening phase is left out of accuracy (it is mostly known moves).
    let candidates = [
        ("accuracy", phase_gap(r, Phase::Middlegame, Phase::Endgame)),
        ("time", clock_finding(&r.time)),
        ("time", fast_finding(&r.time)),
        ("results", color_finding(r)),
        ("openings", opening_issue(games, &fams)),
        ("motifs", motif_issue(&r.motifs, analyzed)),
    ];
    let mut best: BTreeMap<&'static str, Issue> = BTreeMap::new();
    for (area, c) in candidates {
        let Some((finding, z)) = c else { continue };
        if best.get(area).is_none_or(|b| b.z < z) {
            best.insert(area, Issue { area, z, finding });
        }
    }
    let mut issues: Vec<Issue> = best.into_values().collect();
    issues.sort_by(|a, b| b.z.total_cmp(&a.z));
    issues.truncate(ISSUES);
    (findings, issues)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{Outcome, Source, Termination},
        insights::{Mistake, MotifHit, Scan, report},
        review::MoveClass,
    };

    /// White wins, Black loses; middlegames around 90, endgames around 50; every game allows a
    /// fork, a few also a pin.
    fn game(id: i64) -> GameFacts {
        let white = id % 2 == 0;
        let wobble = (id % 5) as f64;
        let hit = |theme: &'static str| MotifHit { theme, missed: false, arrow: None };
        let motifs = if id % 10 == 0 { vec![hit("fork"), hit("pin")] } else { vec![hit("fork")] };
        let mistake = Mistake { ply: 9, class: MoveClass::Blunder, before: String::new(), after: String::new(), played: String::new(), previous: None, motifs };
        GameFacts {
            id,
            played_at: id,
            source: Source::Lichess,
            time_class: None,
            base_s: None,
            increment_s: None,
            color: if white { Side::White } else { Side::Black },
            outcome: if white { Outcome::Win } else { Outcome::Loss },
            termination: Termination::Resignation,
            opening: Some(if white { "Italian Game" } else { "Sicilian Defense" }.into()),
            opponent: String::new(),
            rating_before: None,
            rating_after: None,
            opponent_rating_before: None,
            vs_computer: false,
            analysis_id: Some(id),
            accuracy: Some(70.0),
            moves: Vec::new(),
            scan: Scan { mistakes: vec![mistake], phases: [None, Some(88.0 + wobble), Some(48.0 + wobble)] },
        }
    }

    #[test]
    fn issues_need_clear_gaps_and_keep_one_per_area() {
        let all: Vec<GameFacts> = (1..=30).map(game).collect();
        let r = report(&all, 100);
        let f = &r.findings;
        let Some(Finding::Phase { low, high, ids, .. }) = &f.accuracy else { panic!("{:?}", f.accuracy) };
        assert_eq!((*low, *high, ids.len()), (Phase::Endgame, Phase::Middlegame, 30));
        let Some(Finding::Color { low, low_tally, .. }) = &f.results else { panic!("{:?}", f.results) };
        assert_eq!((*low, low_tally.games()), (Side::Black, 15));
        let Some(Finding::Openings { best, worst }) = &f.openings else { panic!("{:?}", f.openings) };
        assert_eq!((best.family.as_str(), worst.family.as_str()), ("Italian Game", "Sicilian Defense"));
        assert!(f.time.is_none(), "no clocks");
        let trend = f.motifs.as_ref().unwrap();
        assert_eq!((trend.theme.as_str(), trend.early, trend.late, trend.clear), ("fork", 10.0, 10.0, false));

        // Accuracy, results and motifs; each opening is the only one of its color, so no
        // opening is below the user's other games with that color.
        let mut areas: Vec<&str> = r.overview.issues.iter().map(|i| i.area).collect();
        assert!(r.overview.issues.windows(2).all(|w| w[0].z >= w[1].z), "strongest first");
        areas.sort_unstable();
        assert_eq!(areas, ["accuracy", "motifs", "results"]);
        let motif = r.overview.issues.iter().find(|i| i.area == "motifs").unwrap();
        let Finding::Motif { theme, missed, share, games, analyzed, next_theme, .. } = &motif.finding else { panic!() };
        assert_eq!((theme.as_str(), *missed, share.k, share.n, *games, *analyzed, next_theme.as_str()), ("fork", false, 30, 33, 30, 30, "pin"));

        // Too few games: nothing is clear.
        let few = report(&all[..8], 100);
        assert!(few.overview.issues.is_empty() && few.findings.accuracy.is_none() && few.findings.results.is_none());
    }
}
