<script lang="ts">
  // A coach's words: the portrait beside a speech bubble, the name at its top
  // (design system: Coach). One size everywhere. The portraits are Open Peeps (CC0), see
  // THIRD-PARTY-NOTICES.md. Mila's terms are explained in small boxes below her sentences.
  import type { Snippet } from "svelte";
  import { portrait, type CoachId, type TermNote } from "../lib/coach";
  import { m } from "../lib/i18n";

  let { coach, quiet = false, notes = [], children }: { coach: CoachId; quiet?: boolean; notes?: TermNote[]; children: Snippet } = $props();
  const who = $derived(m.coaches[coach]);
</script>

<div class="coach" class:quiet>
  <span class="coach-portrait">
    <img src="{import.meta.env.BASE_URL}{portrait(coach)}" alt={who.portrait} draggable="false" />
  </span>
  <div class="bubble">
    <span class="coach-name">{who.name}</span>
    {@render children()}
    {#if notes.length}
      <dl class="coach-terms">
        {#each notes as n (n.term)}<div class="coach-term"><dt>{n.name}</dt><dd>{n.note}</dd></div>{/each}
      </dl>
    {/if}
  </div>
</div>
