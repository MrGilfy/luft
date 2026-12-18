<script lang="ts" module>
  /** A rating pool to switch to: a platform and a time control (different scales, never mixed). */
  export interface PoolChoice {
    key: string;
    name: string;
    rating: number;
    games: number;
  }
</script>

<script lang="ts">
  // The rating pool as a chip that switches (owner, 2026-12-18): its full name and a chevron; a
  // short menu of the pools there are rated games for, each with its latest rating and its games.
  // With a single pool (the filters left one) the chip is plain and says it follows the filters.
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { tick } from "svelte";
  import { fmt, m } from "../lib/i18n";

  let { pools, value, onchange }: { pools: PoolChoice[]; value: string; onchange: (key: string) => void } = $props();
  const current = $derived(pools.find((p) => p.key === value) ?? pools[0]);
  let open = $state(false);
  let wrap = $state<HTMLElement>();
  let menu = $state<HTMLElement>();

  async function show() {
    open = true;
    await tick();
    menu?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus();
  }
  function close(focusChip = true) {
    open = false;
    if (focusChip) wrap?.querySelector<HTMLButtonElement>(".cat")?.focus();
  }
  function choose(key: string) {
    onchange(key);
    close();
  }
  function onMenuKey(e: KeyboardEvent) {
    const items = [...(menu?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(i + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus();
    } else if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      items[e.key === "Home" ? 0 : items.length - 1]?.focus();
    } else if (e.key === "Escape" || e.key === "Tab") {
      if (e.key === "Escape") e.preventDefault();
      close(e.key === "Escape");
    }
  }
  function onWindowClick(e: MouseEvent) {
    if (open && wrap && !wrap.contains(e.target as Node)) close(false);
  }
</script>

<svelte:window onclick={onWindowClick} />

{#if current}
  {#if pools.length < 2}
    <span class="cat" title={fmt(m.games.poolFollows, { pool: current.name })}>{current.name}</span>
  {:else}
    <span class="pool" bind:this={wrap}>
      <button
        class="cat"
        aria-haspopup="menu"
        aria-expanded={open}
        title={m.games.poolSwitch}
        onclick={() => (open ? close() : void show())}
        onkeydown={(e) => {
          if (e.key === "ArrowDown" && !open) {
            e.preventDefault();
            void show();
          }
        }}
      >{current.name}<ChevronDown size={14} strokeWidth={2.2} aria-hidden="true" /></button>
      {#if open}
        <div class="menu" role="menu" aria-label={m.games.poolSwitch} bind:this={menu} tabindex="-1" onkeydown={onMenuKey}>
          {#each pools as p (p.key)}
            <button role="menuitemradio" aria-checked={p.key === current.key} tabindex={p.key === current.key ? 0 : -1} onclick={() => choose(p.key)}>
              {p.name}<span class="r"><b class="num">{p.rating}</b>{fmt(m.games.poolGames, { n: p.games })}</span>
            </button>
          {/each}
        </div>
      {/if}
    </span>
  {/if}
{/if}
