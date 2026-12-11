<script lang="ts">
  import { onMount } from "svelte";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import House from "@lucide/svelte/icons/house";
  import { app } from "../lib/app.svelte";
  import { fmt, m } from "../lib/i18n";
  import { inApp, ipc, type Platform } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";

  const platforms: Platform[] = ["chesscom", "lichess"];
  /** Games are imported only for a linked account; the note says so instead of promising it. */
  const linked = $derived(!!settings.value.accounts[app.platform]);

  let area: HTMLDivElement;
  let status = $state<string | null>(null);
  let statusTimer: ReturnType<typeof setTimeout> | undefined;

  function say(message: string) {
    status = message;
    clearTimeout(statusTimer);
    statusTimer = setTimeout(() => (status = null), 6000);
  }

  // The native page is positioned exactly over this element (logical px of the window).
  function reportBounds() {
    if (!area) return;
    const r = area.getBoundingClientRect();
    void ipc.playSetBounds({ x: r.left, y: r.top, width: r.width, height: r.height });
  }

  // Show the chosen platform; hide all pages when leaving the play screen.
  $effect(() => {
    void ipc.playShow(app.platform);
  });

  onMount(() => {
    reportBounds();
    const observer = new ResizeObserver(reportBounds);
    observer.observe(area);
    window.addEventListener("resize", reportBounds);

    const unlistenDownload = ipc.onDownload((e) => {
      const text = { started: m.play.downloadStarted, finished: m.play.downloadFinished, failed: m.play.downloadFailed }[e.status];
      say(fmt(text, { file: e.file || "…" }));
    });
    const unlistenExternal = ipc.onExternal((e) => say(fmt(m.play.openedExternally, { host: e.host })));

    return () => {
      observer.disconnect();
      window.removeEventListener("resize", reportBounds);
      unlistenDownload.then((f) => f());
      unlistenExternal.then((f) => f());
      clearTimeout(statusTimer);
      void ipc.playShow(null);
    };
  });
</script>

<section class="play" aria-label={m.nav.play}>
  <div class="play-bar">
    <div class="seg" role="group" aria-label={m.play.platformLabel}>
      {#each platforms as p (p)}
        <button aria-pressed={app.platform === p} onclick={() => (app.platform = p)}>{m.sites[p]}</button>
      {/each}
    </div>
    <button class="btn md icon ghost" title={m.play.back} aria-label={m.play.back} onclick={() => ipc.playBack()}>
      <ArrowLeft size={20} strokeWidth={2} />
    </button>
    <button class="btn md icon ghost" title={m.play.reload} aria-label={m.play.reload} onclick={() => ipc.playReload()}>
      <RotateCw size={20} strokeWidth={1.9} />
    </button>
    <button class="btn md icon ghost" title={m.play.home} aria-label={m.play.home} onclick={() => ipc.playHome()}>
      <House size={20} strokeWidth={1.9} />
    </button>
    <span class="hint" aria-live="polite">
      {#if status}{status}{:else if linked}{m.play.importNote}{:else}{fmt(m.play.importUnlinked, { site: m.sites[app.platform] })}
        <button class="link-btn" onclick={() => app.showSettings("accounts")}>{m.play.linkAccount}</button>{/if}
    </span>
  </div>

  <!-- Reserved area. In the app the native page covers it completely; what is drawn here is
       only visible while the page loads or in the browser preview. -->
  <div class="embed" bind:this={area}>
    <div class="ph">
      <strong>{fmt(m.play.loading, { site: m.sites[app.platform] })}</strong>
      {inApp ? m.play.embedNote : m.play.previewOnly}
    </div>
  </div>
</section>
