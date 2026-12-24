<script lang="ts">
  // The steps of an opening lesson, the current one in the accent; a click goes to the step.
  import { m } from "../lib/i18n";
  import { lessonRun, type LessonPhase } from "../lib/lessonRun.svelte";

  const t = m.openings.lesson;
  const now = $derived<LessonPhase>(lessonRun.phase === "end" ? "try" : lessonRun.phase);
  const steps = $derived([
    { id: "watch", go: () => lessonRun.again() },
    { id: "try", go: () => lessonRun.toTry() },
    ...(lessonRun.hasWhatIf() ? [{ id: "whatIf", go: () => lessonRun.toWhatIf() } as const] : []),
  ] as const);
</script>

<ol class="lesson-steps" aria-label={t.phasesLabel}>
  {#each steps as s (s.id)}
    <li aria-current={s.id === now ? "step" : undefined}><button disabled={s.id === now} onclick={s.go}>{t.phases[s.id]}</button></li>
  {/each}
</ol>
