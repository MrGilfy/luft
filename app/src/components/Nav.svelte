<script lang="ts">
  import type { Component } from "svelte";
  import ChessKnight from "@lucide/svelte/icons/chess-knight";
  import ChartSpline from "@lucide/svelte/icons/chart-spline";
  import Puzzle from "@lucide/svelte/icons/puzzle";
  import GitBranch from "@lucide/svelte/icons/git-branch";
  import ChartColumn from "@lucide/svelte/icons/chart-column";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import { app, type Screen } from "../lib/app.svelte";
  import { m } from "../lib/i18n";
  import { layout } from "../lib/layout.svelte";
  import AnalysisQueue from "./AnalysisQueue.svelte";
  import BrandMark from "./BrandMark.svelte";
  import UpdateHint from "./UpdateHint.svelte";

  const main: { screen: Screen; label: string; icon: Component }[] = [
    { screen: "play", label: m.nav.play, icon: ChessKnight },
    { screen: "review", label: m.nav.review, icon: ChartSpline },
    { screen: "puzzles", label: m.nav.puzzles, icon: Puzzle },
    { screen: "openings", label: m.nav.openings, icon: GitBranch },
    { screen: "insights", label: m.nav.insights, icon: ChartColumn },
  ];
</script>

<nav class="nav" aria-label={m.nav.label}>
  <div class="brand"><BrandMark /><span class="brand-name">{m.app.name}</span></div>

  {#each main as item (item.screen)}
    <button
      class="nav-item"
      aria-label={item.label}
      title={layout.rail ? item.label : undefined}
      aria-current={app.screen === item.screen ? "page" : undefined}
      onclick={() => app.go(item.screen)}
    >
      <item.icon size={22} strokeWidth={1.75} aria-hidden="true" /><span class="nav-label">{item.label}</span>
    </button>
  {/each}

  <div class="nav-spacer"></div>

  <AnalysisQueue />
  <UpdateHint />

  <button
    class="nav-item"
    aria-label={m.nav.settings}
    title={layout.rail ? m.nav.settings : undefined}
    aria-current={app.screen === "settings" ? "page" : undefined}
    onclick={() => app.go("settings")}
  >
    <SlidersHorizontal size={22} strokeWidth={1.75} aria-hidden="true" /><span class="nav-label">{m.nav.settings}</span>
  </button>
</nav>
