<script lang="ts">
  // Openings tab: one table per color, by family (most played first), variations under a
  // family, families under 5 games gathered in "Other". Every row opens its games.
  import { fmt, m } from "../../lib/i18n";
  import { insights } from "../../lib/insights.svelte";
  import type { Average, InsightsReport, OpeningRow, Side } from "../../lib/ipc";
  import Score from "./Score.svelte";
  import Wdl from "./Wdl.svelte";
  import { openingsSentence } from "./findings";
  import { acc1 } from "./names";

  let { report }: { report: InsightsReport } = $props();
  const tables = $derived([
    { side: "white" as Side, title: m.insights.asWhite, rows: report.openings.white },
    { side: "black" as Side, title: m.insights.asBlack, rows: report.openings.black },
  ]);
  const games = (r: OpeningRow) => r.group.tally.won + r.group.tally.drawn + r.group.tally.lost;

  function name(row: OpeningRow, family: OpeningRow | null): string {
    if (row.name) return row.name;
    if (row.group.key === "other") return m.insights.other;
    return family && family.group.key === "family" ? m.insights.noVariation : m.insights.unknownOpening;
  }

  function open(side: Side, row: OpeningRow, family: OpeningRow | null) {
    const color = m.games.sides[side];
    const label =
      family && family.group.key === "family"
        ? fmt(m.insights.sel.variation, { family: family.name ?? "", variation: name(row, family), color })
        : fmt(m.insights.sel.opening, { opening: name(row, family), color });
    insights.show(label, row.group.ids);
  }
</script>

{#snippet accuracy(a: Average | null)}
  {#if !a}<span class="faint">—</span>
  {:else if a.n < 5}<span class="faint num">({a.n})</span>
  {:else}<span class="num" class:faint={a.n < 10}>{acc1(a.mean)}</span> <span class="faint num">({a.n})</span>{/if}
{/snippet}

{#snippet line(side: Side, row: OpeningRow, family: OpeningRow | null)}
  {@const key = `${side}:${row.name ?? "other"}`}
  {@const expanded = insights.open.includes(key)}
  <tr class="row" class:var={family !== null} tabindex="0" onclick={() => open(side, row, family)} onkeydown={(e) => e.key === "Enter" && open(side, row, family)}>
    <td class="name">
      {#if family === null}
        {#if row.children.length}
          <button
            class="caret"
            aria-expanded={expanded}
            title={expanded ? m.insights.hideVariations : m.insights.showVariations}
            onclick={(e) => {
              e.stopPropagation();
              insights.toggleOpen(key);
            }}>{expanded ? "▾" : "▸"}</button>
        {:else}<span class="caret-space"></span>{/if}
      {/if}
      {name(row, family)}
      {#if row.group.key === "other"}<span class="sub indent">{fmt(m.insights.otherSub, { n: row.children.length || 1 })}</span>{/if}
    </td>
    <td class="n r num">{games(row)}</td>
    <td><Wdl tally={row.group.tally} width={100} /></td>
    <td class="score"><Score tally={row.group.tally} /></td>
    <td class="r nowrap">{@render accuracy(row.accuracy)}</td>
    <td class="r nowrap">{@render accuracy(row.opening_accuracy)}</td>
  </tr>
  {#if family === null && expanded}
    {#each row.children as child (child.name ?? "-")}{@render line(side, child, row)}{/each}
  {/if}
{/snippet}

<p class="ins-finding" class:quiet={!report.findings.openings}>{openingsSentence(report)}</p>
{#each tables as table (table.side)}
  <div class="ins-sub-head">
    <span class="label">{table.title}</span>
    {#if table.side === "white"}<span class="aside">{m.insights.openingsAside}</span>{/if}
  </div>
  {#if table.rows.length}
    <table class="ins-table">
      <thead>
        <tr>
          <th>{m.insights.heads.opening}</th><th class="r">{m.insights.heads.games}</th><th>{m.insights.heads.wdl}</th><th>{m.insights.heads.score}</th>
          <th class="r" title={m.insights.accuracyTitle}>{m.insights.heads.accuracy}</th><th class="r" title={m.insights.inOpeningTitle}>{m.insights.heads.inOpening}</th>
        </tr>
      </thead>
      <tbody>
        {#each table.rows as row (row.name ?? "other")}{@render line(table.side, row, null)}{/each}
      </tbody>
    </table>
  {:else}
    <p class="ins-also">{m.insights.noColorGames}</p>
  {/if}
{/each}
