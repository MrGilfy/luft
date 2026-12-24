<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Nav from "./components/Nav.svelte";
  import Games from "./screens/Games.svelte";
  import Play from "./screens/Play.svelte";
  import Review from "./screens/Review.svelte";
  import Insights from "./screens/Insights.svelte";
  import Openings from "./screens/Openings.svelte";
  import Placeholder from "./screens/Placeholder.svelte";
  import Puzzles from "./screens/Puzzles.svelte";
  import Settings from "./screens/Settings.svelte";
  import Welcome from "./screens/Welcome.svelte";
  import { analysis } from "./lib/analysis.svelte";
  import { app } from "./lib/app.svelte";
  import { engine } from "./lib/engine.svelte";
  import { ipc } from "./lib/ipc";
  import { settings } from "./lib/settings.svelte";
  import { update } from "./lib/update.svelte";

  // First start: the setup screen replaces the whole app (no play page).
  const onboarding = $derived(!settings.value.onboarded);

  // The engines rest until the first screen is known; tell the backend when it is not Play
  // (rule 1: no engine work while Play is open; Play reports itself).
  onMount(() => {
    // Whether there is an engine at all (and the packaging, for the hints), from the start.
    analysis.start();
    engine.start();
    // Windows only: whether a newer release is out, a few seconds after the start.
    update.start();
    if (onboarding || app.screen !== "play") void ipc.playShow(null);
  });

  // Leaving Play brings the sidebar back and ends full screen.
  $effect(() => {
    if (app.screen !== "play") untrack(() => app.leftPlay());
  });

  // Play's keys (caught natively, also while the page has the keyboard) and full screen ended
  // by the window manager.
  onMount(() => {
    const unlistenKeys = ipc.onShortcut((s) => {
      if (app.screen !== "play" || onboarding) return;
      if (s === "toggle-sidebar") app.toggleSidebar();
      else if (s === "toggle-fullscreen") app.setFullscreen(!app.fullscreen);
      else app.setFullscreen(false);
    });
    const unlistenFull = ipc.onWindowFullscreen((on) => {
      if (!on) app.fullscreenEnded();
    });
    // Whether the platforms' pages can be reached; heard outside Play too, a game may load there.
    const unlistenPages = ipc.onReachable((e) => app.pageReachable(e));
    return () => {
      unlistenPages.then((f) => f());
      unlistenKeys.then((f) => f());
      unlistenFull.then((f) => f());
    };
  });

  // "Start screen: Last used" opens where the app was left.
  $effect(() => {
    void app.screen;
    void app.platform;
    app.remember();
  });

</script>

{#if onboarding}
  <Welcome />
{:else}
  <div class="app" class:bare={app.bare} class:playing={app.screen === "play"}>
    {#if !app.bare}<Nav />{/if}
    <main>
      {#if app.screen === "play"}
        <Play />
      {:else if app.screen === "settings"}
        <Settings />
      {:else if app.screen === "review" && app.reviewId !== null}
        <Review id={app.reviewId} />
      {:else if app.screen === "review"}
        <Games />
      {:else if app.screen === "puzzles"}
        <Puzzles />
      {:else if app.screen === "insights"}
        <Insights />
      {:else if app.screen === "openings"}
        <Openings />
      {:else}
        <Placeholder screen={app.screen} />
      {/if}
    </main>
  </div>
{/if}

