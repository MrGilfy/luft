<script lang="ts">
  // The opening explorer below the lesson, on an opening's page and in the analysis board
  // (docs/opening-explorer-plan.md): how often each move is played from `fen` by Lichess players
  // of your band and time control, with White wins / draws / Black wins. The band is asked once;
  // where it has too few games all ratings are shown, with a note. Nothing while Play is open.
  import { onMount } from "svelte";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import { BANDS, compact as short, games, share, wdl } from "../lib/explorer";
  import { count, monthLabel } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type ExplorerAnswer, type ExplorerBand, type ExplorerSpeed, type ExplorerStatus } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";
  import { app } from "../lib/app.svelte";

  let {
    fen,
    mark = null,
    answersTo = null,
    rows = 5,
    compact = false,
    collapsible = false,
  }: {
    /** The position; `null` shows only a short line (Try before your first move). */
    fen: string | null;
    /** A move to mark (UCI): the line's next move, the line's answer or the game's move. */
    mark?: { uci: string; label: "line" | "game"; san?: string } | null;
    /** In Try: the SAN of your last move ("Answers to 3.Bc4"). */
    answersTo?: string | null;
    rows?: number;
    /** Where room is short (the analysis board): the download as one short line. */
    compact?: boolean;
    /** The analysis board: the heading folds it away (remembered); in a small window it starts
     *  folded, so the move list stays in view. */
    collapsible?: boolean;
  } = $props();

  const OPEN_KEY = "luft.explorerOpen";
  /** Below this window height the folded explorer leaves the move list its room. */
  const SMALL = 760;
  function startOpen(): boolean {
    if (!collapsible) return true;
    if (typeof window !== "undefined" && window.innerHeight < SMALL) return false;
    try {
      return localStorage.getItem(OPEN_KEY) !== "false";
    } catch {
      return true;
    }
  }
  let open = $state(startOpen());
  function toggle() {
    open = !open;
    try {
      localStorage.setItem(OPEN_KEY, String(open));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
  }

  const t = m.explorer;
  const band = $derived(settings.value.openings.explorer_band);
  const speed = $derived(settings.value.openings.explorer_speed ?? "rapid");
  let answer = $state<ExplorerAnswer | null>(null);
  let status = $state<ExplorerStatus | null>(null);
  let asked = 0;

  async function look(f: string, b: ExplorerBand, s: ExplorerSpeed) {
    const mine = ++asked;
    try {
      const a = await ipc.explorerLookup(f, s, b);
      if (mine === asked) answer = a;
    } catch (e) {
      if (mine === asked) answer = { state: "damaged", error: String(e) };
    }
  }

  $effect(() => {
    // Until the band is chosen, look with a middle band to learn whether there is data at all.
    if (fen && open) void look(fen, band ?? "1400-1800", speed);
  });

  onMount(() => {
    const off = ipc.onExplorerStatus((s) => {
      const was = status?.phase;
      status = s;
      // A finished download: look again.
      if (was && was !== "idle" && s.phase === "idle" && fen) void look(fen, band ?? "1400-1800", speed);
    });
    return () => void off.then((f) => f());
  });

  const downloading = $derived(status !== null && ["checking", "downloading", "paused", "verifying"].includes(status.phase));
  const percent = $derived(status?.total ? Math.round((100 * status.downloaded) / status.total) : 0);
  const hasData = $derived(answer?.state === "moves" || answer?.state === "few");
  const shown = $derived(answer?.state === "moves" ? answer.moves.slice(0, rows) : []);
  const markRow = $derived(answer?.state === "moves" && mark ? answer.moves.findIndex((r) => r.uci === mark.uci) : -1);
  // The marked move always shows, also below the first rows.
  const extra = $derived(answer?.state === "moves" && markRow >= rows ? answer.moves[markRow] : null);
  // The marked move is not in the data here (too few games in this band): said below the rows.
  const markMissing = $derived(answer?.state === "moves" && mark?.san && markRow < 0 ? mark : null);

  function setBand(b: ExplorerBand) {
    void settings.update((s) => (s.openings.explorer_band = b));
  }
  function setSpeed(s: ExplorerSpeed) {
    void settings.update((x) => (x.openings.explorer_speed = s));
  }
  function download() {
    status = status ? { ...status, phase: "checking" } : null;
    void ipc.explorerDownload();
  }
  const month = (mo: string) => monthLabel(mo.replace("-", "/"));
</script>

<section class="ex" class:folded={!open} aria-label={t.title}>
  <div class="ex-head">
    {#if collapsible}
      <button class="ex-title ex-toggle" aria-expanded={open} title={open ? t.fold : t.unfold} onclick={toggle}><ChevronRight size={14} strokeWidth={2.4} aria-hidden="true" />{t.title}</button>
    {:else}
      <span class="ex-title">
        {#if answersTo}{@const [before, after] = t.answers.split("{san}")}{before}<span class="san">{answersTo}</span>{after}{:else}{t.title}{/if}
      </span>
    {/if}
    {#if hasData && band && open}
      <select class="ex-select" aria-label={t.bandLabel} value={band} onchange={(e) => setBand(e.currentTarget.value as ExplorerBand)}>
        {#each BANDS as b (b)}<option value={b}>{t.bands[b]}</option>{/each}
      </select>
      <select class="ex-select" aria-label={t.speedLabel} value={speed} onchange={(e) => setSpeed(e.currentTarget.value as ExplorerSpeed)}>
        <option value="blitz">{t.speeds.blitz}</option>
        <option value="rapid">{t.speeds.rapid}</option>
      </select>
    {/if}
  </div>

  {#if !open}
    <!-- Folded: the heading only. -->
  {:else if !fen}
    <p class="ex-note">{t.empty}</p>
  {:else if answer === null}
    <p class="ex-note">&nbsp;</p>
  {:else if answer.state === "paused"}
    <p class="ex-note">{t.paused}</p>
  {:else if answer.state === "missing"}
    {#if downloading}
      <p class="ex-note">{t.downloading} <span class="num">{percent}%</span></p>
    {:else}
      <p class="ex-note">{compact ? t.missingShort : t.missing} <button class="link-btn" onclick={download}>{t.download}</button></p>
      {#if status?.phase === "failed" && status.error}<p class="ex-note ex-error" role="alert">{fmt(t.failed, { error: status.error })}</p>{/if}
    {/if}
  {:else if answer.state === "newer"}
    <p class="ex-note">{t.newer} <button class="link-btn" onclick={() => app.showSettings("openings")}>{t.settings}</button></p>
  {:else if answer.state === "damaged"}
    <p class="ex-note">{fmt(t.damaged, { error: answer.error })}</p>
  {:else if !band}
    <p class="ex-note">{t.ask}</p>
    <div class="ex-bands" role="group" aria-label={t.bandLabel}>
      {#each BANDS as b (b)}<button class="btn sm" onclick={() => setBand(b)}>{t.bands[b]}</button>{/each}
    </div>
  {:else if answer.state === "few"}
    <p class="ex-note">{t.few}</p>
  {:else if answer.state === "moves"}
    {#if answer.fallback}<p class="ex-note fallback">{t.fallback}</p>{/if}
    <table class="ex-table">
      <tbody>
        {#each extra ? [...shown, extra] : shown as r (r.uci)}
          {@const [w, d, b] = wdl(r)}
          <tr class:is-mark={mark?.uci === r.uci}>
            <td class="ex-san"><span class="san">{r.san}</span>{#if mark?.uci === r.uci}<span class="ex-tag">{t[mark.label]}</span>{/if}</td>
            <td class="ex-pct num">{share(r, answer.total)}%</td>
            <td class="ex-n num" title={count(games(r))}>{short(games(r))}</td>
            <td class="ex-bar-cell">
              <div class="ex-bar" title={fmt(t.rowTitle, { white: w, draws: d, black: b })}>
                {#if w > 0}<span class="w" style="flex: {w} 1 0">{w >= 14 ? `${w}%` : ""}</span>{/if}{#if d > 0}<span class="d" style="flex: {d} 1 0">{d >= 14 ? `${d}%` : ""}</span>{/if}{#if b > 0}<span class="b" style="flex: {b} 1 0">{b >= 14 ? `${b}%` : ""}</span>{/if}
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if markMissing}
      {@const [before, after] = t.tooFew.split("{san}")}
      <p class="ex-note ex-missing">{before}<span class="san">{markMissing.san}</span>{fmt(after, { label: t[markMissing.label] })}</p>
    {/if}
    <p class="ex-foot">{answer.note ? fmt(t.footNote, { month: month(answer.month), note: answer.note, games: short(answer.total) }) : fmt(t.foot, { month: month(answer.month), games: short(answer.total) })}</p>
  {/if}
</section>
