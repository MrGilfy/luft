//! Insights: statistics over the user's own finished games.
//!
//! Pure computations: the store hands in one [`GameFacts`] per game (only games whose side is
//! known, already filtered), and [`report`] groups them. Every group carries the ids of its
//! games, so a number in the UI can open exactly those games.
//!
//! Sample sizes: every share comes with its 95 % range (Wilson
//! interval), and the UI shows a share only from 5 games on, faded below 10. Ratings are never
//! mixed: one rating series per source and time class ("pool").

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    game::{Outcome, Side, Source, Termination, TimeClass},
    review::Phase,
};

mod findings;
pub mod motifs;
mod scan;
mod time;
pub use findings::{FamilyScore, Finding, Findings, Issue, MotifTrend, Share};
pub use motifs::{Board, Mistake, MotifHit, MotifsTab};
pub use scan::{Scan, scan};
pub use time::{Bucket, ControlTime, MoveRef, PhaseTime, TimeTab, UserMove};

/// A move counts for the mistake buckets and for phase accuracy only while the game is open:
/// the mover's expected points before it lie strictly between these. In a decided position
/// hardly any move loses enough to count as a mistake, and almost every move scores high on
/// accuracy, so decided stretches (late endgames, mostly) would look better than they were.
/// Owner's decisions, 2026-12-03 (time) and 2026-12-03 (phases).
pub const OPEN_EP: (f64, f64) = (0.10, 0.90);
/// A game counts for a phase's accuracy with at least this many own moves in open positions.
pub const PHASE_MOVES_MIN: usize = 3;

const DAY_MS: i64 = 86_400_000;
/// "The last three months" of the accuracy trend.
const RECENT_MS: i64 = 91 * DAY_MS;
/// Families with fewer games per color are listed under "Other".
pub const FAMILY_MIN: u32 = 5;
/// A group needs this many games before it is compared with another (finding sentences, trends).
pub const COMPARE_MIN: u32 = 10;
/// Games in the running mean of the accuracy, and the games before it is drawn.
const RUNNING: usize = 10;
const RUNNING_FIRST: usize = 5;
/// The last games on the overview.
const LAST_GAMES: usize = 20;

/// What Insights needs to know about one game, seen from the user's side.
#[derive(Clone, Debug, PartialEq)]
pub struct GameFacts {
    pub id: i64,
    pub played_at: i64,
    pub source: Source,
    pub time_class: Option<TimeClass>,
    pub base_s: Option<u32>,
    pub increment_s: Option<u32>,
    pub color: Side,
    pub outcome: Outcome,
    pub termination: Termination,
    pub opening: Option<String>,
    pub opponent: String,
    pub rating_before: Option<i32>,
    pub rating_after: Option<i32>,
    pub opponent_rating_before: Option<i32>,
    pub vs_computer: bool,
    /// The game's current analysis (`None` without one) and the user's accuracy in it.
    pub analysis_id: Option<i64>,
    pub accuracy: Option<f64>,
    /// The user's own moves in order, with their clocks and, from the current analysis, their
    /// class, phase and expected points. Empty for games from a set-up position.
    pub moves: Vec<UserMove>,
    /// What [`scan`] reads from the current analysis (mistakes, phase accuracy); filled in by
    /// the caller, empty without an analysis.
    pub scan: Scan,
}

impl GameFacts {
    /// The user's accuracy in one phase, over moves in open positions (from the scan).
    pub fn phase_accuracy(&self, phase: Phase) -> Option<f64> {
        let i = match phase {
            Phase::Opening => 0,
            Phase::Middlegame => 1,
            Phase::Endgame => 2,
        };
        self.scan.phases[i]
    }
}

/// Expected points before a move say the game was still open.
pub fn is_open(ep_before: Option<f64>) -> bool {
    ep_before.is_some_and(|ep| ep > OPEN_EP.0 && ep < OPEN_EP.1)
}

/// Wins, draws and losses of a group, with the score and its 95 % range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Tally {
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
    /// Points per game, 0..1 (a draw is half a point).
    pub score: f64,
    pub low: f64,
    pub high: f64,
}

impl Tally {
    pub fn of<'a>(games: impl IntoIterator<Item = &'a GameFacts>) -> Self {
        let mut t = Tally::default();
        for g in games {
            match g.outcome {
                Outcome::Win => t.won += 1,
                Outcome::Draw => t.drawn += 1,
                Outcome::Loss => t.lost += 1,
            }
        }
        let n = t.games();
        if n > 0 {
            t.score = (f64::from(t.won) + f64::from(t.drawn) / 2.0) / f64::from(n);
            (t.low, t.high) = wilson(t.score, n);
        } else {
            (t.low, t.high) = (0.0, 1.0);
        }
        t
    }

    pub fn games(&self) -> u32 {
        self.won + self.drawn + self.lost
    }
}

/// Wilson 95 % interval of a share `p` from `n` trials (draws count as half a point, which keeps
/// the interval a fair approximation).
pub fn wilson(p: f64, n: u32) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let n = f64::from(n);
    let z = 1.96_f64;
    let z2 = z * z;
    let centre = (p + z2 / (2.0 * n)) / (1.0 + z2 / n);
    let half = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / (1.0 + z2 / n);
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

/// A mean with its 95 % range (normal approximation) and the number of values behind it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Mean {
    pub mean: f64,
    pub low: f64,
    pub high: f64,
    pub n: u32,
}

impl Mean {
    pub fn of(values: &[f64]) -> Option<Self> {
        let n = values.len();
        if n == 0 {
            return None;
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let var = if n > 1 { values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64 } else { 0.0 };
        let half = 1.96 * var.sqrt() / (n as f64).sqrt();
        Some(Mean { mean, low: mean - half, high: mean + half, n: n as u32 })
    }

    /// The two ranges do not overlap.
    pub fn apart(&self, other: &Mean) -> bool {
        self.high < other.low || other.high < self.low
    }
}

/// Opening family and variation from a name like "Italian Game: Two Knights Defense, Modern
/// Bishop's Opening": the family is the part before the colon, the variation the first part
/// after it.
pub fn opening_parts(name: &str) -> (&str, Option<&str>) {
    match name.split_once(':') {
        Some((family, rest)) => {
            let variation = rest.split(',').next().map(str::trim).filter(|v| !v.is_empty());
            (family.trim(), variation)
        }
        None => (name.trim(), None),
    }
}

/// The opponent's strength from both ratings before the game (opponent minus user).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Strength {
    MuchWeaker,
    Weaker,
    Similar,
    Stronger,
    MuchStronger,
}

impl Strength {
    pub const ALL: [Strength; 5] = [Strength::MuchWeaker, Strength::Weaker, Strength::Similar, Strength::Stronger, Strength::MuchStronger];

    /// Up to 100 points either way is "similar", beyond 200 "much".
    pub fn of(difference: i32) -> Self {
        match difference {
            d if d < -200 => Strength::MuchWeaker,
            d if d < -100 => Strength::Weaker,
            d if d <= 100 => Strength::Similar,
            d if d <= 200 => Strength::Stronger,
            _ => Strength::MuchStronger,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Strength::MuchWeaker => "much-weaker",
            Strength::Weaker => "weaker",
            Strength::Similar => "similar",
            Strength::Stronger => "stronger",
            Strength::MuchStronger => "much-stronger",
        }
    }
}

/// A group of games: what it is (`key`, an id for the UI's wording), its results and its games.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub key: String,
    pub tally: Tally,
    pub ids: Vec<i64>,
}

impl Group {
    fn of(key: impl Into<String>, games: &[&GameFacts]) -> Self {
        Group { key: key.into(), tally: Tally::of(games.iter().copied()), ids: games.iter().map(|g| g.id).collect() }
    }
}

/// The mean of a value over the analyzed games of a group (`None` without any).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Average {
    pub mean: f64,
    pub n: u32,
}

fn average(games: &[&GameFacts], pick: impl Fn(&GameFacts) -> Option<f64>) -> Option<Average> {
    let values: Vec<f64> = games.iter().filter_map(|g| pick(g)).collect();
    (!values.is_empty()).then(|| Average { mean: values.iter().sum::<f64>() / values.len() as f64, n: values.len() as u32 })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    /// Games in the selection, and how many of them have a current analysis.
    pub games: u32,
    pub analyzed: u32,
    pub overview: Overview,
    pub results: Results,
    pub openings: Openings,
    pub accuracy: AccuracyTab,
    pub time: TimeTab,
    pub motifs: MotifsTab,
    /// One finding per tab where the numbers carry one.
    pub findings: Findings,
}

/// The Accuracy tab: every analyzed game, and the three phases (from moves in open positions).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AccuracyTab {
    /// Oldest first.
    pub games: Vec<AccuracyPoint>,
    pub phases: Vec<PhaseAccuracy>,
    /// The user's analyzed moves in the phases: in open positions, and left out as decided.
    pub open_moves: u32,
    pub decided_moves: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AccuracyPoint {
    pub id: i64,
    pub played_at: i64,
    pub opponent: String,
    pub game: Option<f64>,
    pub opening: Option<f64>,
    pub middlegame: Option<f64>,
    pub endgame: Option<f64>,
}

/// One phase over the games that reached it: the mean with its range, and every game's value.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PhaseAccuracy {
    pub phase: Phase,
    pub mean: Option<Mean>,
    pub values: Vec<f64>,
    pub ids: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Overview {
    pub score: Group,
    pub accuracy: Option<AccuracySummary>,
    /// Rating pools, most games first.
    pub pools: Vec<Pool>,
    /// The last games, oldest first.
    pub last: Vec<LastGame>,
    /// The three biggest issues (fewer when fewer are clear), strongest first.
    pub issues: Vec<Issue>,
    /// The latest Mistakes, Misses and Blunders as boards (newest first), and all of them.
    pub latest: Vec<Board>,
    pub mistakes: Vec<MoveRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AccuracySummary {
    pub mean: Mean,
    /// The running mean of the last 10 analyzed games, from the 5th game on, oldest first.
    pub running: Vec<f64>,
    /// The last three months and the games before, when both have enough games.
    pub recent: Option<Mean>,
    pub before: Option<Mean>,
    pub ids: Vec<i64>,
}

/// One rating series: a source and a time class. Never mixed with another.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pool {
    pub source: Source,
    pub time_class: Option<TimeClass>,
    pub ids: Vec<i64>,
    /// Played at and the user's rating after the game, oldest first.
    pub points: Vec<(i64, i32)>,
    /// The first this many points are a provisional rating (see [`provisional`]).
    pub provisional: usize,
}

/// How many leading games of a pool had a provisional rating. Neither platform's data says it,
/// so it is read off the changes: a new rating moves by 40 to 120 points a game and settles
/// down; it counts as settled at the first three rated games in a row that moved it by less
/// than 30 (games that did not move it are skipped). 0 if that is not within the first 25 games.
pub fn provisional(changes: &[Option<i32>]) -> usize {
    const SETTLED: i32 = 30;
    const RUN: usize = 3;
    const WITHIN: usize = 25;
    let mut run_start = None;
    let mut run = 0;
    for (i, change) in changes.iter().enumerate().take(WITHIN) {
        match change {
            Some(0) | None => continue,
            Some(c) if c.abs() < SETTLED => {
                if run == 0 {
                    run_start = Some(i);
                }
                run += 1;
                if run == RUN {
                    return run_start.unwrap_or(0);
                }
            }
            Some(_) => run = 0,
        }
    }
    0
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LastGame {
    pub id: i64,
    pub played_at: i64,
    pub outcome: Outcome,
    pub color: Side,
    pub opponent: String,
    pub opening: Option<String>,
    pub accuracy: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Results {
    pub colors: Vec<Group>,
    pub time_classes: Vec<TimeClassGroup>,
    /// All five strengths, in order, empty ones included (games against computers left out).
    pub strength: Vec<Group>,
    /// How games end, by termination, most frequent first.
    pub won_by: Vec<Group>,
    pub lost_by: Vec<Group>,
    pub drawn_by: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimeClassGroup {
    pub group: Group,
    /// The clocks played in this class (base and increment in seconds), most played first.
    pub controls: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Openings {
    pub white: Vec<OpeningRow>,
    pub black: Vec<OpeningRow>,
}

/// A family (or, under it, a variation) with its games and accuracies.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OpeningRow {
    /// Family or variation name; `None` for "Other" (as a family) or "no variation".
    pub name: Option<String>,
    pub group: Group,
    pub accuracy: Option<Average>,
    pub opening_accuracy: Option<Average>,
    /// Variations of a family, or the families gathered in "Other". Empty when there is only one.
    pub children: Vec<OpeningRow>,
}

/// Groups the games (already filtered, oldest or newest first) into the report. `now` (UTC ms)
/// places the last three months.
pub fn report(games: &[GameFacts], now: i64) -> Report {
    let mut sorted: Vec<&GameFacts> = games.iter().collect();
    sorted.sort_by_key(|g| (g.played_at, g.id));
    let analyzed: Vec<&GameFacts> = sorted.iter().copied().filter(|g| g.accuracy.is_some()).collect();
    let mut r = Report {
        games: sorted.len() as u32,
        analyzed: analyzed.len() as u32,
        overview: overview(&sorted, &analyzed, now),
        results: results(&sorted),
        openings: Openings { white: openings(&sorted, Side::White), black: openings(&sorted, Side::Black) },
        accuracy: accuracy_tab(&analyzed),
        time: time::time_tab(&sorted),
        motifs: motifs::motifs_tab(&analyzed),
        findings: Findings { accuracy: None, results: None, openings: None, time: None, motifs: None },
    };
    (r.findings, r.overview.issues) = findings::findings(&r, &sorted, &analyzed);
    r
}

fn accuracy_tab(analyzed: &[&GameFacts]) -> AccuracyTab {
    let games = analyzed
        .iter()
        .map(|g| AccuracyPoint {
            id: g.id,
            played_at: g.played_at,
            opponent: g.opponent.clone(),
            game: g.accuracy,
            opening: g.phase_accuracy(Phase::Opening),
            middlegame: g.phase_accuracy(Phase::Middlegame),
            endgame: g.phase_accuracy(Phase::Endgame),
        })
        .collect::<Vec<_>>();
    let phases = [Phase::Opening, Phase::Middlegame, Phase::Endgame]
        .into_iter()
        .map(|phase| {
            let pick = |p: &AccuracyPoint| match phase {
                Phase::Opening => p.opening,
                Phase::Middlegame => p.middlegame,
                Phase::Endgame => p.endgame,
            };
            let reached: Vec<(i64, f64)> = games.iter().filter_map(|p| pick(p).map(|v| (p.id, v))).collect();
            let values: Vec<f64> = reached.iter().map(|r| r.1).collect();
            PhaseAccuracy { phase, mean: Mean::of(&values), values, ids: reached.iter().map(|r| r.0).collect() }
        })
        .collect();
    let in_phases = || analyzed.iter().flat_map(|g| g.moves.iter()).filter(|m| m.phase.is_some() && m.class.is_some());
    let open_moves = in_phases().filter(|m| is_open(m.ep_before)).count() as u32;
    AccuracyTab { games, phases, open_moves, decided_moves: in_phases().count() as u32 - open_moves }
}

fn overview(games: &[&GameFacts], analyzed: &[&GameFacts], now: i64) -> Overview {
    let accuracy = (!analyzed.is_empty()).then(|| {
        let values: Vec<f64> = analyzed.iter().filter_map(|g| g.accuracy).collect();
        let running = (RUNNING_FIRST.saturating_sub(1)..values.len())
            .map(|i| {
                let window = &values[i.saturating_sub(RUNNING - 1)..=i];
                window.iter().sum::<f64>() / window.len() as f64
            })
            .collect();
        let split = |recent: bool| -> Vec<f64> {
            analyzed
                .iter()
                .filter(|g| (g.played_at >= now - RECENT_MS) == recent)
                .filter_map(|g| g.accuracy)
                .collect()
        };
        let (recent, before) = (Mean::of(&split(true)), Mean::of(&split(false)));
        let enough = |m: &Option<Mean>| m.is_some_and(|m| m.n >= COMPARE_MIN);
        let both = enough(&recent) && enough(&before);
        AccuracySummary {
            mean: Mean::of(&values).expect("analyzed games have an accuracy"),
            running,
            recent: if both { recent } else { None },
            before: if both { before } else { None },
            ids: analyzed.iter().map(|g| g.id).collect(),
        }
    });

    // Each pool with the rating change of every game (for the provisional start).
    type Series = (Pool, Vec<Option<i32>>);
    let mut pools: BTreeMap<(&'static str, &'static str), Series> = BTreeMap::new();
    for g in games {
        let Some(rating) = g.rating_after else { continue };
        if g.vs_computer {
            continue;
        }
        let key = (g.source.id(), g.time_class.map_or("", TimeClass::id));
        let (pool, changes) = pools
            .entry(key)
            .or_insert_with(|| (Pool { source: g.source, time_class: g.time_class, ids: Vec::new(), points: Vec::new(), provisional: 0 }, Vec::new()));
        pool.ids.push(g.id);
        pool.points.push((g.played_at, rating));
        changes.push(g.rating_before.map(|before| rating - before));
    }
    let mut pools: Vec<Pool> = pools
        .into_values()
        .map(|(mut pool, changes)| {
            pool.provisional = provisional(&changes);
            pool
        })
        .collect();
    pools.sort_by_key(|p| std::cmp::Reverse(p.ids.len()));

    let last = games[games.len().saturating_sub(LAST_GAMES)..]
        .iter()
        .map(|g| LastGame {
            id: g.id,
            played_at: g.played_at,
            outcome: g.outcome,
            color: g.color,
            opponent: g.opponent.clone(),
            opening: g.opening.clone(),
            accuracy: g.accuracy,
        })
        .collect();

    let (latest, mistakes) = motifs::latest(analyzed);
    Overview { score: Group::of("all", games), accuracy, pools, last, issues: Vec::new(), latest, mistakes }
}

fn results(games: &[&GameFacts]) -> Results {
    let colors = [Side::White, Side::Black]
        .into_iter()
        .map(|side| Group::of(side.id(), &games.iter().copied().filter(|g| g.color == side).collect::<Vec<_>>()))
        .collect();

    let time_classes = TimeClass::ALL
        .into_iter()
        .filter_map(|class| {
            let list: Vec<&GameFacts> = games.iter().copied().filter(|g| g.time_class == Some(class)).collect();
            if list.is_empty() {
                return None;
            }
            let mut controls: BTreeMap<(u32, u32), u32> = BTreeMap::new();
            for g in &list {
                if let Some(base) = g.base_s {
                    *controls.entry((base, g.increment_s.unwrap_or(0))).or_default() += 1;
                }
            }
            let mut controls: Vec<((u32, u32), u32)> = controls.into_iter().collect();
            controls.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            Some(TimeClassGroup { group: Group::of(class.id(), &list), controls: controls.into_iter().map(|(c, _)| c).collect() })
        })
        .collect();

    let strength = Strength::ALL
        .into_iter()
        .map(|s| {
            let list: Vec<&GameFacts> = games
                .iter()
                .copied()
                .filter(|g| !g.vs_computer)
                .filter(|g| matches!((g.rating_before, g.opponent_rating_before), (Some(me), Some(them)) if Strength::of(them - me) == s))
                .collect();
            Group::of(s.id(), &list)
        })
        .collect();

    let endings = |outcome: Outcome| -> Vec<Group> {
        let mut by: BTreeMap<&'static str, Vec<&GameFacts>> = BTreeMap::new();
        for g in games.iter().copied().filter(|g| g.outcome == outcome) {
            by.entry(g.termination.id()).or_default().push(g);
        }
        let mut list: Vec<Group> = by.into_iter().map(|(k, l)| Group::of(k, &l)).collect();
        list.sort_by(|a, b| b.ids.len().cmp(&a.ids.len()).then(a.key.cmp(&b.key)));
        list
    };

    Results {
        colors,
        time_classes,
        strength,
        won_by: endings(Outcome::Win),
        lost_by: endings(Outcome::Loss),
        drawn_by: endings(Outcome::Draw),
    }
}

fn row(name: Option<String>, key: &str, games: &[&GameFacts], children: Vec<OpeningRow>) -> OpeningRow {
    OpeningRow {
        name,
        group: Group::of(key, games),
        accuracy: average(games, |g| g.accuracy),
        opening_accuracy: average(games, |g| g.phase_accuracy(Phase::Opening)),
        children,
    }
}

/// Most games first, then by name.
fn by_size(map: BTreeMap<String, Vec<&GameFacts>>) -> Vec<(String, Vec<&GameFacts>)> {
    let mut list: Vec<(String, Vec<&GameFacts>)> = map.into_iter().collect();
    list.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    list
}

fn openings(games: &[&GameFacts], side: Side) -> Vec<OpeningRow> {
    let mut families: BTreeMap<String, Vec<&GameFacts>> = BTreeMap::new();
    for g in games.iter().copied().filter(|g| g.color == side) {
        let family = g.opening.as_deref().map_or("", |n| opening_parts(n).0);
        families.entry(family.to_owned()).or_default().push(g);
    }
    let mut rows = Vec::new();
    let mut other: Vec<(String, Vec<&GameFacts>)> = Vec::new();
    for (family, list) in by_size(families) {
        if family.is_empty() || (list.len() as u32) < FAMILY_MIN {
            other.push((family, list));
            continue;
        }
        let mut variations: BTreeMap<String, Vec<&GameFacts>> = BTreeMap::new();
        for g in &list {
            let variation = g.opening.as_deref().and_then(|n| opening_parts(n).1).unwrap_or("");
            variations.entry(variation.to_owned()).or_default().push(g);
        }
        let children = if variations.len() > 1 {
            by_size(variations)
                .into_iter()
                .map(|(v, l)| row((!v.is_empty()).then_some(v), "variation", &l, Vec::new()))
                .collect()
        } else {
            Vec::new()
        };
        rows.push(row(Some(family), "family", &list, children));
    }
    if !other.is_empty() {
        let all: Vec<&GameFacts> = other.iter().flat_map(|(_, l)| l.iter().copied()).collect();
        let children = other.into_iter().map(|(f, l)| row((!f.is_empty()).then_some(f), "family", &l, Vec::new())).collect();
        rows.push(row(None, "other", &all, children));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: i64, outcome: Outcome) -> GameFacts {
        GameFacts {
            id,
            played_at: id * DAY_MS,
            source: Source::Chesscom,
            time_class: Some(TimeClass::Rapid),
            base_s: Some(600),
            increment_s: Some(0),
            color: if id % 2 == 0 { Side::White } else { Side::Black },
            outcome,
            termination: Termination::Resignation,
            opening: Some("Italian Game: Giuoco Piano, Main Line".into()),
            opponent: format!("opponent {id}"),
            rating_before: Some(1000),
            rating_after: Some(1000 + id as i32),
            opponent_rating_before: Some(1000),
            vs_computer: false,
            analysis_id: None,
            accuracy: None,
            moves: Vec::new(),
            scan: Scan::default(),
        }
    }

    /// An analyzed own move: phase and expected points before it.
    fn mv(ply: u32, phase: Phase, ep_before: f64) -> UserMove {
        UserMove { ply, clock_ms: None, class: Some(crate::review::MoveClass::Good), phase: Some(phase), ep_before: Some(ep_before), ep_after: None }
    }

    #[test]
    fn phase_accuracy_comes_from_the_scan_and_the_decided_moves_are_counted() {
        use Phase::*;
        let mut one = game(1, Outcome::Win);
        (one.analysis_id, one.accuracy) = (Some(1), Some(70.0));
        one.moves = vec![mv(1, Opening, 0.5), mv(3, Middlegame, 0.6), mv(5, Endgame, 0.95), mv(7, Endgame, 0.05)];
        one.scan.phases = [Some(90.0), Some(60.0), None];
        let mut two = game(2, Outcome::Loss);
        (two.analysis_id, two.accuracy) = (Some(2), Some(60.0));
        two.moves = vec![mv(2, Endgame, 0.3)];
        two.scan.phases = [None, None, Some(50.0)];
        // A third game without an analysis.
        let r = report(&[one, two, game(3, Outcome::Draw)], 10 * DAY_MS);
        assert_eq!(r.accuracy.games.len(), 2);
        let [opening, middlegame, endgame] = &r.accuracy.phases[..] else { panic!() };
        assert_eq!((opening.ids.clone(), middlegame.ids.clone(), endgame.ids.clone()), (vec![1], vec![1], vec![2]));
        assert_eq!((middlegame.mean.map(|m| m.mean), endgame.mean.map(|m| m.mean)), (Some(60.0), Some(50.0)));
        assert_eq!((r.accuracy.open_moves, r.accuracy.decided_moves), (3, 2));
        assert_eq!((r.accuracy.games[0].game, r.accuracy.games[0].opening), (Some(70.0), Some(90.0)));
        assert_eq!(r.openings.black[0].opening_accuracy.map(|a| (a.mean, a.n)), Some((90.0, 1)), "the opening column uses the same values");
    }

    #[test]
    fn wilson_matches_a_known_value_and_stays_in_bounds() {
        // 6 of 10: 31.3 % to 83.2 % (standard Wilson score interval).
        let (lo, hi) = wilson(0.6, 10);
        assert!((lo - 0.3127).abs() < 0.001, "{lo}");
        assert!((hi - 0.8318).abs() < 0.001, "{hi}");
        assert_eq!(wilson(1.0, 3).1, 1.0);
        assert_eq!(wilson(0.0, 3).0, 0.0);
        assert_eq!(wilson(0.5, 0), (0.0, 1.0));
    }

    #[test]
    fn a_tally_counts_draws_as_half_a_point() {
        let games = [game(1, Outcome::Win), game(2, Outcome::Draw), game(3, Outcome::Loss), game(4, Outcome::Win)];
        let t = Tally::of(&games);
        assert_eq!((t.won, t.drawn, t.lost, t.games()), (2, 1, 1, 4));
        assert!((t.score - 0.625).abs() < 1e-9);
        assert!(t.low < t.score && t.score < t.high);
    }

    #[test]
    fn means_overlap_unless_their_ranges_are_apart() {
        let a = Mean::of(&[60.0, 62.0, 61.0, 59.0, 63.0]).unwrap();
        let b = Mean::of(&[80.0, 82.0, 81.0, 79.0, 83.0]).unwrap();
        let c = Mean::of(&[40.0, 90.0, 55.0, 75.0, 70.0]).unwrap();
        assert!(a.apart(&b));
        assert!(!a.apart(&c));
        assert_eq!(Mean::of(&[]), None);
        assert_eq!(Mean::of(&[70.0]).map(|m| (m.low, m.high)), Some((70.0, 70.0)));
    }

    #[test]
    fn opening_names_split_into_family_and_variation() {
        assert_eq!(opening_parts("Italian Game: Two Knights Defense, Modern Bishop's Opening"), ("Italian Game", Some("Two Knights Defense")));
        assert_eq!(opening_parts("King's Pawn Game: Wayward Queen Attack"), ("King's Pawn Game", Some("Wayward Queen Attack")));
        assert_eq!(opening_parts("Philidor Defense"), ("Philidor Defense", None));
    }

    #[test]
    fn strength_buckets_have_their_edges_on_the_similar_side() {
        assert_eq!(Strength::of(-201), Strength::MuchWeaker);
        assert_eq!(Strength::of(-200), Strength::Weaker);
        assert_eq!(Strength::of(-101), Strength::Weaker);
        assert_eq!(Strength::of(-100), Strength::Similar);
        assert_eq!(Strength::of(100), Strength::Similar);
        assert_eq!(Strength::of(101), Strength::Stronger);
        assert_eq!(Strength::of(201), Strength::MuchStronger);
    }

    #[test]
    fn small_families_go_to_other_and_variations_only_show_when_there_are_several() {
        let mut games = Vec::new();
        for id in 1..=12 {
            let mut g = game(id * 2, Outcome::Win); // even ids: White
            g.opening = Some(if id <= 4 { "Italian Game: Giuoco Piano".into() } else if id <= 6 { "Italian Game: Evans Gambit".into() } else { "Italian Game".into() });
            games.push(g);
        }
        for (i, name) in ["Ruy Lopez", "Ruy Lopez: Berlin Defense", "Scotch Game", "Vienna Game"].iter().enumerate() {
            let mut g = game(100 + i as i64 * 2, Outcome::Loss);
            g.opening = Some((*name).into());
            games.push(g);
        }
        let r = report(&games, 400 * DAY_MS);
        let white = &r.openings.white;
        assert_eq!(white.len(), 2);
        assert_eq!(white[0].name.as_deref(), Some("Italian Game"));
        assert_eq!(white[0].group.ids.len(), 12);
        let variations: Vec<(Option<&str>, usize)> = white[0].children.iter().map(|c| (c.name.as_deref(), c.group.ids.len())).collect();
        assert_eq!(variations, vec![(None, 6), (Some("Giuoco Piano"), 4), (Some("Evans Gambit"), 2)]);
        assert_eq!(white[1].name, None);
        assert_eq!(white[1].group.key, "other");
        assert_eq!(white[1].group.tally.lost, 4);
        let others: Vec<&str> = white[1].children.iter().filter_map(|c| c.name.as_deref()).collect();
        assert_eq!(others, vec!["Ruy Lopez", "Scotch Game", "Vienna Game"]);
        assert!(r.openings.black.is_empty());
    }

    #[test]
    fn strength_leaves_out_computers_and_games_without_both_ratings() {
        let mut a = game(1, Outcome::Win);
        a.opponent_rating_before = Some(1250);
        let mut b = game(2, Outcome::Loss);
        b.vs_computer = true;
        let mut c = game(3, Outcome::Draw);
        c.opponent_rating_before = None;
        let d = game(4, Outcome::Win);
        let r = report(&[a, b, c, d], 0);
        let counts: Vec<(String, usize)> = r.results.strength.iter().map(|g| (g.key.clone(), g.ids.len())).collect();
        assert_eq!(
            counts,
            vec![("much-weaker".into(), 0), ("weaker".into(), 0), ("similar".into(), 1), ("stronger".into(), 0), ("much-stronger".into(), 1)]
        );
    }

    #[test]
    fn a_provisional_start_ends_at_three_small_changes_in_a_row() {
        // A new account's first rated games (invented): big swings, then three small ones in a row.
        let start = [0, 0, 0, -110, -85, 70, 55, -48, 41, -35, 44, 38, 31, -33, -36, 27, 25, 22, -21, 19, 18, 15];
        assert_eq!(provisional(&start.map(Some)), 15);
        assert_eq!(provisional(&[Some(8), Some(-8), Some(9), Some(-8)]), 0, "settled from the start");
        assert_eq!(provisional(&[Some(60), None, Some(20), Some(0), Some(-20), Some(10)]), 2, "unknown and unchanged are skipped");
        assert_eq!(provisional(&[Some(60); 30]), 0, "never settles within 25 games: nothing marked");
    }

    #[test]
    fn pools_never_mix_sources_or_time_classes() {
        let mut games: Vec<GameFacts> = (1..=4).map(|i| game(i, Outcome::Win)).collect();
        games[1].source = Source::Lichess;
        games[2].time_class = Some(TimeClass::Blitz);
        games[3].vs_computer = true;
        let r = report(&games, 0);
        let pools: Vec<(Source, Option<TimeClass>, Vec<i64>)> = r.overview.pools.iter().map(|p| (p.source, p.time_class, p.ids.clone())).collect();
        assert_eq!(pools.len(), 3);
        assert!(pools.contains(&(Source::Chesscom, Some(TimeClass::Rapid), vec![1])));
        assert!(pools.contains(&(Source::Lichess, Some(TimeClass::Rapid), vec![2])));
        assert!(pools.contains(&(Source::Chesscom, Some(TimeClass::Blitz), vec![3])));
    }

    #[test]
    fn the_accuracy_summary_has_a_running_mean_and_compares_only_with_enough_games() {
        let now = 400 * DAY_MS;
        let mut games = Vec::new();
        for id in 1..=30 {
            let mut g = game(id, Outcome::Win);
            // 20 old games at 60, 10 recent ones at 80.
            g.played_at = if id <= 20 { id * DAY_MS } else { now - (31 - id) * DAY_MS };
            (g.analysis_id, g.accuracy) = (Some(id), Some(if id <= 20 { 60.0 } else { 80.0 }));
            games.push(g);
        }
        games.push(game(99, Outcome::Loss)); // not analyzed
        let r = report(&games, now);
        assert_eq!((r.games, r.analyzed), (31, 30));
        let acc = r.overview.accuracy.unwrap();
        assert_eq!(acc.running.len(), 26);
        assert_eq!(acc.running[0], 60.0);
        assert_eq!(*acc.running.last().unwrap(), 80.0);
        assert_eq!(acc.recent.map(|m| m.n), Some(10));
        assert_eq!(acc.before.map(|m| m.n), Some(20));

        let few: Vec<GameFacts> = games.into_iter().filter(|g| g.id > 15).collect();
        let r = report(&few, now);
        let acc = r.overview.accuracy.unwrap();
        assert_eq!((acc.recent, acc.before), (None, None));
    }

    #[test]
    fn results_group_by_color_time_class_and_ending() {
        let mut games: Vec<GameFacts> = (1..=6).map(|i| game(i, if i <= 3 { Outcome::Win } else { Outcome::Loss })).collect();
        games[0].termination = Termination::Checkmate;
        games[5].termination = Termination::Timeout;
        games[5].increment_s = Some(5);
        games[4].time_class = Some(TimeClass::Bullet);
        games[4].base_s = Some(60);
        let r = report(&games, 0);
        assert_eq!(r.results.colors.iter().map(|g| (g.key.as_str(), g.ids.len())).collect::<Vec<_>>(), vec![("white", 3), ("black", 3)]);
        let classes: Vec<(&str, Vec<(u32, u32)>)> = r.results.time_classes.iter().map(|t| (t.group.key.as_str(), t.controls.clone())).collect();
        assert_eq!(classes, vec![("bullet", vec![(60, 0)]), ("rapid", vec![(600, 0), (600, 5)])]);
        let won: Vec<(&str, usize)> = r.results.won_by.iter().map(|g| (g.key.as_str(), g.ids.len())).collect();
        assert_eq!(won, vec![("resignation", 2), ("checkmate", 1)]);
        let lost: Vec<(&str, usize)> = r.results.lost_by.iter().map(|g| (g.key.as_str(), g.ids.len())).collect();
        assert_eq!(lost, vec![("resignation", 2), ("timeout", 1)]);
        assert_eq!(r.overview.last.len(), 6);
        assert_eq!(r.overview.last[0].id, 1);
    }
}
