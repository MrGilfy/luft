<script lang="ts">
  // The choice of coach: Burl, Mila or no coach (the plain standard sentences). A radio group of
  // cards (design system: Coach). In Settings → Review each card has the description and a sample
  // line; on the welcome screen (`compact`) a short line and smaller portraits.
  // The portraits are Open Peeps (CC0), see THIRD-PARTY-NOTICES.md.
  import MessageSquareText from "@lucide/svelte/icons/message-square-text";
  import type { Voice } from "../lib/ipc";
  import { m } from "../lib/i18n";
  import { settings } from "../lib/settings.svelte";

  let { compact = false, labelledby }: { compact?: boolean; labelledby?: string } = $props();

  const choices: { value: Voice; name: string; short: string; description: string; sample: string; portrait: string | null; alt: string }[] = [
    { value: "burl", name: m.coaches.burl.name, short: m.coaches.burl.short, description: m.coaches.burl.description, sample: m.coaches.burl.sample, portrait: "coaches/burl.svg", alt: m.coaches.burl.portrait },
    { value: "mila", name: m.coaches.mila.name, short: m.coaches.mila.short, description: m.coaches.mila.description, sample: m.coaches.mila.sample, portrait: "coaches/mila.svg", alt: m.coaches.mila.portrait },
    { value: "standard", name: m.coaches.none.name, short: m.coaches.none.short, description: m.coaches.none.description, sample: m.coaches.none.sample, portrait: null, alt: "" },
  ];
  const chosen = $derived(settings.value.review.voice);

  function choose(value: Voice) {
    void settings.update((s) => (s.review.voice = value));
  }

  // Arrow keys move the choice, as in any radio group.
  function onkeydown(e: KeyboardEvent) {
    const step = e.key === "ArrowDown" || e.key === "ArrowRight" ? 1 : e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const i = choices.findIndex((c) => c.value === chosen);
    const next = choices[(i + step + choices.length) % choices.length];
    choose(next.value);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-coach="${next.value}"]`)?.focus();
  }
</script>

<div class="coach-choice" class:compact role="radiogroup" aria-labelledby={labelledby} tabindex="-1" {onkeydown}>
  {#each choices as c (c.value)}
    <button
      class="coach-option"
      role="radio"
      aria-checked={chosen === c.value}
      tabindex={chosen === c.value ? 0 : -1}
      data-coach={c.value}
      onclick={() => choose(c.value)}
    >
      {#if c.portrait}
        <span class="coach-portrait"><img src="{import.meta.env.BASE_URL}{c.portrait}" alt={c.alt} draggable="false" /></span>
      {:else}
        <span class="coach-portrait none" aria-hidden="true"><MessageSquareText size={compact ? 26 : 34} strokeWidth={1.6} /></span>
      {/if}
      <span class="coach-option-text">
        <span class="coach-option-name">{c.name}{#if chosen === c.value && !compact}<span class="coach-chosen">{m.coaches.chosen}</span>{/if}</span>
        <span class="coach-option-desc">{compact ? c.short : c.description}</span>
        {#if !compact}<span class="coach-option-sample">“{c.sample}”</span>{/if}
      </span>
    </button>
  {/each}
</div>
