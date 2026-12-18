<script lang="ts" module>
  export interface Option<V extends string> {
    value: V;
    label: string;
    title?: string;
    disabled?: boolean;
  }
</script>

<script lang="ts" generics="T extends string">
  // One choice of a choice row (design system "Choice rows"): the options share the row's width
  // equally, only the chosen one has a surface. Single choice is a radio group (arrows move and
  // choose). A filter (`multi`) starts with All and allows several options; choosing all of
  // them, or All, goes back to All (the empty list). Arrows move between the options there,
  // Space or Enter toggles.
  import type { Snippet } from "svelte";
  import { m } from "../lib/i18n";

  let {
    label,
    options,
    value,
    values,
    multi = false,
    disabled = false,
    inline = false,
    item,
    onchange,
    onchangeall,
  }: {
    /** Read out for the group (the row's label). */
    label: string;
    options: Option<T>[];
    /** Single choice: the chosen value. */
    value?: T;
    /** Filter: the chosen values, empty for All. */
    values?: T[];
    multi?: boolean;
    disabled?: boolean;
    /** Outside a choice row (a chart's head, the play bar): as wide as it needs, the options
     *  still equally wide (as wide as the longest). */
    inline?: boolean;
    /** An option's content beyond its label (a pawn, a count). */
    item?: Snippet<[Option<T>]>;
    onchange?: (value: T) => void;
    onchangeall?: (values: T[]) => void;
  } = $props();

  let group = $state<HTMLDivElement>();
  const chosen = $derived(values ?? []);
  const usable = $derived(options.filter((o) => !o.disabled));

  function toggle(v: T) {
    const next = chosen.includes(v) ? chosen.filter((x) => x !== v) : [...chosen, v];
    // Every usable option chosen is the same as All.
    onchangeall?.(usable.every((o) => next.includes(o.value)) ? [] : next);
  }

  function onkeydown(e: KeyboardEvent) {
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(e.key)) return;
    const buttons = [...(group?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    if (!buttons.length) return;
    e.preventDefault();
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const step = e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 1;
    const next = e.key === "Home" ? 0 : e.key === "End" ? buttons.length - 1 : (at + step + buttons.length) % buttons.length;
    buttons[next].focus();
    // A radio group chooses as the focus moves.
    if (!multi) buttons[next].click();
  }

  // Roving focus: Tab enters at the chosen option (or the first) and leaves the group.
  const focusAt = $derived(multi ? (chosen.length ? options.findIndex((o) => o.value === chosen[0]) + 1 : 0) : Math.max(0, options.findIndex((o) => o.value === value)));
</script>

{#if multi}
  <div class="opts" class:inline role="group" aria-label={label} bind:this={group}>
    <button {onkeydown} aria-pressed={chosen.length === 0} tabindex={focusAt === 0 ? 0 : -1} {disabled} onclick={() => onchangeall?.([])}>{m.choice.all}</button>
    {#each options as o, i (o.value)}
      <button {onkeydown} aria-pressed={chosen.includes(o.value)} tabindex={focusAt === i + 1 ? 0 : -1} title={o.title} disabled={disabled || o.disabled} onclick={() => toggle(o.value)}>{#if item}{@render item(o)}{:else}{o.label}{/if}</button>
    {/each}
  </div>
{:else}
  <div class="opts" class:inline role="radiogroup" aria-label={label} bind:this={group}>
    {#each options as o, i (o.value)}
      <button {onkeydown} role="radio" aria-checked={o.value === value} tabindex={focusAt === i ? 0 : -1} title={o.title} disabled={disabled || o.disabled} onclick={() => o.value !== value && onchange?.(o.value)}>{#if item}{@render item(o)}{:else}{o.label}{/if}</button>
    {/each}
  </div>
{/if}
