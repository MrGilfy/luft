<script lang="ts">
  // The opponent's most frequent other moves in a lesson, the most frequent first: how many of 100
  // games go that way and a check mark once answered. At the lesson's end and in "What if …?".
  import Check from "@lucide/svelte/icons/check";
  import { fmt, m } from "../lib/i18n";
  import { lessonRun } from "../lib/lessonRun.svelte";
  import { numbered, sansOf } from "../lib/openings.svelte";
  import { whatIf } from "../lib/whatIf.svelte";

  const t = m.openings.lesson.whatIf;
  const rows = $derived(
    (lessonRun.lesson?.deviations ?? []).map((d) => {
      const at = d.before.length;
      return { d, san: numbered(at, sansOf([...d.before, d.their])[at]), instead: numbered(at, sansOf(lessonRun.lesson!.uci)[at]) };
    }),
  );
</script>

<ul class="lib-rows what-if">
  {#each rows as { d, san, instead }, i (d.id)}
    <li>
      <button class="lib-row" title={fmt(t.rowTitle, { san })} onclick={() => lessonRun.toWhatIf(i)}>
        <span class="lib-row-name"><span class="san">{san}</span><span class="lib-card-sub">{fmt(t.instead, { san: instead })}</span>{#if whatIf.done.includes(d.id)}<Check size={16} strokeWidth={2.4} aria-label={t.answered} />{/if}</span>
        <span class="n num" title={fmt(t.shareTitle, { n: d.share })}>{fmt(t.share, { n: d.share })}</span>
      </button>
    </li>
  {/each}
</ul>
