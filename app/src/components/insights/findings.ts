// The findings in words: one sentence on top of each tab, and the overview's issue cards. The
// numbers come from the Rust side (`insights::findings`), which only reports a comparison with
// enough games or moves on both sides and 95 % ranges that do not overlap; when it reports
// none, the sentence says why from the tab's own numbers.
import { fmt, m } from "../../lib/i18n";
import type { Finding, InsightGroup, InsightsReport, Issue, MoveRef, Tally } from "../../lib/ipc";
import { acc1, cap, clockText, motifName, pct, pct1 } from "./names";

const games = (t: Tally) => t.won + t.drawn + t.lost;
const phase = (p: keyof typeof m.insights.phaseNames) => m.insights.phaseNames[p].toLowerCase();
const COMPARE = 10;

export function accuracySentence(r: InsightsReport): string {
  const f = r.findings.accuracy;
  let text: string;
  if (f?.kind === "phase") {
    text = fmt(m.insights.find.phase, {
      low: phase(f.low),
      high: phase(f.high),
      lowMean: acc1(f.low_mean.mean),
      highMean: acc1(f.high_mean.mean),
      n: f.low_mean.n,
      m: f.high_mean.n,
    });
  } else {
    const enough = r.accuracy.phases.filter((p) => p.mean && p.mean.n >= COMPARE).length;
    text = enough >= 2 ? m.insights.find.phaseNone : m.insights.find.phaseFew;
  }
  const a = r.overview.accuracy;
  if (a?.recent && a.before && a.recent.n >= COMPARE && a.before.n >= COMPARE && (a.recent.high < a.before.low || a.before.high < a.recent.low)) {
    const up = a.recent.mean > a.before.mean;
    text += ` ${fmt(up ? m.insights.find.trendUp : m.insights.find.trendDown, { now: acc1(a.recent.mean), before: acc1(a.before.mean) })}`;
  }
  return text;
}

export function resultsSentence(r: InsightsReport): string | null {
  const f = r.findings.results;
  if (f?.kind === "color") {
    const high = f.low === "white" ? "black" : "white";
    return fmt(m.insights.find.color, {
      high: m.games.sides[high],
      low: m.games.sides[f.low],
      highScore: pct(f.high_tally.score),
      lowScore: pct(f.low_tally.score),
      n: games(f.high_tally),
      m: games(f.low_tally),
    });
  }
  const [w, b] = r.results.colors as (InsightGroup | undefined)[];
  // With one color filtered out there is nothing to compare.
  if (!w || !b || games(w.tally) === 0 || games(b.tally) === 0) return null;
  if (games(w.tally) < COMPARE || games(b.tally) < COMPARE) return m.insights.find.colorFew;
  return fmt(m.insights.find.colorNone, { white: pct(w.tally.score), black: pct(b.tally.score) });
}

export function openingsSentence(r: InsightsReport): string {
  const f = r.findings.openings;
  if (f?.kind === "openings") {
    return fmt(m.insights.find.openings, {
      best: f.best.family,
      bestColor: m.games.sides[f.best.color],
      bestScore: pct(f.best.tally.score),
      bestN: games(f.best.tally),
      worst: f.worst.family,
      worstColor: m.games.sides[f.worst.color],
      worstScore: pct(f.worst.tally.score),
      worstN: games(f.worst.tally),
    });
  }
  const named = [
    ...r.openings.white.map((row) => ({ row, side: "white" as const })),
    ...r.openings.black.map((row) => ({ row, side: "black" as const })),
  ].filter((x) => x.row.name !== null && x.row.group.key !== "other");
  const enough = named.filter((x) => games(x.row.group.tally) >= COMPARE);
  if (enough.length < 2) return m.insights.find.openingsFew;
  const top = enough.reduce((a, b) => (games(b.row.group.tally) > games(a.row.group.tally) ? b : a));
  return fmt(m.insights.find.openingsNone, {
    name: top.row.name ?? "",
    color: m.games.sides[top.side],
    n: games(top.row.group.tally),
    score: pct(top.row.group.tally.score),
  });
}

export function timeSentence(r: InsightsReport): string | null {
  const t = r.time;
  if (t.timed === 0) return null;
  const f = r.findings.time;
  let text: string;
  if (f?.kind === "clock") {
    text = fmt(m.insights.find.clock, { low: pct1(f.low.rate), high: pct1(f.high.rate) });
  } else {
    const low = t.by_clock.find((b) => b.key === "0-10");
    text = low && low.moves >= 30 ? m.insights.find.clockNone : m.insights.find.clockFew;
  }
  const trouble = games(t.trouble.tally);
  const all = trouble + games(t.calm.tally);
  if (all > 0) text += ` ${fmt(m.insights.find.trouble, { n: trouble, m: all })}`;
  return text;
}

export function motifsSentence(r: InsightsReport): string {
  const top = r.motifs.top[0];
  if (!top) return m.insights.find.motifNone;
  let text = fmt(m.insights.find.motif, { theme: cap(motifName(top.theme)), allowed: top.allowed.length, missed: top.missed.length });
  const t = r.findings.motifs;
  if (t && t.theme === top.theme) {
    const v = { early: acc1(t.early), late: acc1(t.late) };
    text += ` ${t.clear ? fmt(t.late < t.early ? m.insights.find.motifLess : m.insights.find.motifMore, v) : m.insights.find.motifUnclear}`;
  }
  return text;
}

/** An issue card: title, sentence, faint evidence, and where it leads. */
export interface IssueCard {
  title: string;
  text: string;
  evidence: string;
  /** The games or moves behind it. */
  ids?: number[];
  moves?: MoveRef[];
  tab: "accuracy" | "time" | "results" | "openings" | "motifs";
  /** A motif to practice. */
  train?: string;
}

const way = (missed: boolean) => (missed ? m.insights.issue.ways.missed : m.insights.issue.ways.allowed);
const count = (n: number) => n.toLocaleString("en-GB");

export function issueCard(issue: Issue): IssueCard {
  const f: Finding = issue.finding;
  const i = m.insights.issue;
  switch (f.kind) {
    case "phase":
      return {
        title: i.phaseTitle[f.low],
        text: fmt(i.phase, { low: phase(f.low), high: phase(f.high), lowMean: acc1(f.low_mean.mean), highMean: acc1(f.high_mean.mean) }),
        evidence: fmt(i.phaseEvidence, { n: f.low_mean.n, m: f.high_mean.n }),
        ids: f.ids,
        tab: "accuracy",
      };
    case "clock":
      return {
        title: i.clockTitle,
        text: fmt(i.clock, { under: f.line_ms ? fmt(i.underTime, { clock: clockText(f.line_ms) }) : i.underShare, low: pct1(f.low.rate), high: pct1(f.high.rate) }),
        evidence: fmt(i.movesEvidence, { n: count(f.low.n), m: count(f.high.n) }),
        moves: f.moves,
        tab: "time",
      };
    case "fast":
      return {
        title: i.fastTitle,
        text: fmt(i.fast, { fast: pct1(f.fast.rate), calm: pct1(f.calm.rate) }),
        evidence: fmt(i.movesEvidence, { n: count(f.fast.n), m: count(f.calm.n) }),
        moves: f.moves,
        tab: "time",
      };
    case "color": {
      const high = f.low === "white" ? "black" : "white";
      return {
        title: fmt(i.colorTitle, { color: m.games.sides[f.low] }),
        text: fmt(i.color, { low: pct(f.low_tally.score), lowColor: m.games.sides[f.low], high: pct(f.high_tally.score), highColor: m.games.sides[high] }),
        evidence: fmt(i.gamesEvidence, { n: games(f.low_tally), m: games(f.high_tally) }),
        ids: f.ids,
        tab: "results",
      };
    }
    case "opening":
      return {
        title: fmt(i.openingTitle, { family: f.family.family, color: m.games.sides[f.family.color] }),
        text: fmt(i.opening, { score: pct(f.family.tally.score), rest: pct(f.rest.score), color: m.games.sides[f.family.color] }),
        evidence: fmt(i.gamesEvidence, { n: games(f.family.tally), m: games(f.rest) }),
        ids: f.family.ids,
        tab: "openings",
      };
    case "openings":
      // Not an issue kind; kept total for the switch.
      return { title: f.worst.family, text: "", evidence: "", ids: f.worst.ids, tab: "openings" };
    case "motif":
      return {
        title: fmt(i.motifTitle, { theme: cap(motifName(f.theme)), way: way(f.missed) }),
        text: fmt(f.missed ? i.motifMissed : i.motifAllowed, { count: f.share.k, games: f.games, analyzed: f.analyzed }),
        evidence: fmt(i.motifEvidence, { theme: motifName(f.next_theme), way: way(f.next_missed), n: f.next.k }),
        moves: f.moves,
        tab: "motifs",
        train: f.theme,
      };
  }
}
