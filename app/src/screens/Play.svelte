<script lang="ts">
  import { onMount } from "svelte";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import House from "@lucide/svelte/icons/house";
  import Maximize from "@lucide/svelte/icons/maximize";
  import Minimize from "@lucide/svelte/icons/minimize";
  import PanelLeftClose from "@lucide/svelte/icons/panel-left-close";
  import PanelLeftOpen from "@lucide/svelte/icons/panel-left-open";
  import { app } from "../lib/app.svelte";
  import { fmt, m } from "../lib/i18n";
  import { inApp, ipc, type Platform } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";
  import Choice from "../components/Choice.svelte";

  const platforms: Platform[] = ["chesscom", "lichess"];
  const page = $derived(app.pages[app.platform]);
  /** Games are imported only for a linked account; without one the bar says so. */
  const linked = $derived(!!settings.value.accounts[app.platform]);
  const sideLabel = $derived(app.sidebarHidden ? m.play.showSidebar : m.play.hideSidebar);
  const fullLabel = $derived(app.fullscreen ? m.play.leaveFullscreen : m.play.fullscreen);

  let area: HTMLDivElement;
  let status = $state<string | null>(null);
  let statusTimer: ReturnType<typeof setTimeout> | undefined;

  function say(message: string, ms = 6000) {
    status = message;
    clearTimeout(statusTimer);
    statusTimer = setTimeout(() => (status = null), ms);
  }

  // The note on how to leave full screen: the first time in a session, for three seconds.
  let noted = false;
  $effect(() => {
    if (app.fullscreen && !noted) {
      noted = true;
      say(m.play.fullscreenNote, 3000);
    }
  });

  /** A button of the play bar: the action, then the keyboard back to the page. */
  function then(action: () => void) {
    action();
    void ipc.playFocus();
  }

  // The same keys while our UI has the keyboard (the page still loading, the browser preview,
  // Windows for now); in the desktop app on Linux they are caught natively before this.
  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      app.toggleSidebar();
    } else if (e.key === "F11" && !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      app.setFullscreen(!app.fullscreen);
    } else if (e.key === "Escape" && app.fullscreen) {
      e.preventDefault();
      app.setFullscreen(false);
    }
  }

  // The native page is positioned exactly over this element (logical px of the window).
  function reportBounds() {
    if (!area) return;
    const r = area.getBoundingClientRect();
    void ipc.playSetBounds({ x: r.left, y: r.top, width: r.width, height: r.height });
  }

  // Our page in place of one that cannot be reached: the keyboard on its button.
  let again = $state<HTMLButtonElement>();
  $effect(() => again?.focus());

  // Show the chosen platform; hide all pages when leaving the play screen.
  $effect(() => {
    void ipc.playShow(app.platform);
  });

  onMount(() => {
    reportBounds();
    const observer = new ResizeObserver(reportBounds);
    observer.observe(area);
    window.addEventListener("resize", reportBounds);
    window.addEventListener("keydown", onKey);

    const unlistenDownload = ipc.onDownload((e) => {
      const text = { started: m.play.downloadStarted, finished: m.play.downloadFinished, failed: m.play.downloadFailed }[e.status];
      say(fmt(text, { file: e.file || "…" }));
    });
    const unlistenExternal = ipc.onExternal((e) => say(fmt(m.play.openedExternally, { host: e.host })));

    return () => {
      observer.disconnect();
      window.removeEventListener("resize", reportBounds);
      window.removeEventListener("keydown", onKey);
      unlistenDownload.then((f) => f());
      unlistenExternal.then((f) => f());
      clearTimeout(statusTimer);
      void ipc.playShow(null);
    };
  });
</script>

<section class="play" aria-label={m.nav.play}>
  <div class="play-bar">
    <Choice inline label={m.play.platformLabel} options={platforms.map((p) => ({ value: p, label: m.sites[p] }))} value={app.platform} onchange={(p) => (app.platform = p)} />
    <button class="btn sm icon-sm ghost play-btn" title={m.play.back} aria-label={m.play.back} onclick={() => ipc.playBack()}>
      <ArrowLeft size={18} strokeWidth={2} />
    </button>
    <button class="btn sm icon-sm ghost play-btn" title={m.play.reload} aria-label={m.play.reload} onclick={() => app.tryAgain(ipc.playReload)}>
      <RotateCw size={18} strokeWidth={1.9} />
    </button>
    <button class="btn sm icon-sm ghost play-btn" title={m.play.home} aria-label={m.play.home} onclick={() => app.tryAgain(ipc.playHome)}>
      <House size={18} strokeWidth={1.9} />
    </button>
    <span class="hint" aria-live="polite">
      <!-- Nothing when all is well ("Finished games are imported automatically"
           removed); a status after an import, or what to do when no account is linked. -->
      {#if status}{status}{:else if !linked}{fmt(m.play.importUnlinked, { site: m.sites[app.platform] })}
        <button class="link-btn" onclick={() => app.showSettings("accounts")}>{m.play.linkAccount}</button>{/if}
    </span>
    {#if !app.fullscreen}
      <button class="btn sm icon-sm ghost play-btn" title={sideLabel} aria-label={sideLabel} aria-pressed={app.sidebarHidden} onclick={() => then(() => app.toggleSidebar())}>
        {#if app.sidebarHidden}<PanelLeftOpen size={18} strokeWidth={1.9} />{:else}<PanelLeftClose size={18} strokeWidth={1.9} />{/if}
      </button>
    {/if}
    <button class="btn sm icon-sm ghost play-btn" title={fullLabel} aria-label={fullLabel} aria-pressed={app.fullscreen} onclick={() => then(() => app.setFullscreen(!app.fullscreen))}>
      {#if app.fullscreen}<Minimize size={18} strokeWidth={1.9} />{:else}<Maximize size={18} strokeWidth={1.9} />{/if}
    </button>
  </div>

  <!-- Reserved area. In the app the native page covers it completely; what is drawn here is
       only visible while the page loads, when it cannot be reached, or in the browser preview. -->
  <div class="embed" class:off={page !== "shown"} bind:this={area}>
    {#if page === "shown"}
      <div class="ph">
        <strong>{fmt(m.play.loading, { site: m.sites[app.platform] })}</strong>
        {inApp ? m.play.embedNote : m.play.previewOnly}
      </div>
    {:else}
      <!-- The native page is hidden while it cannot be reached. -->
      <div class="page-empty" role="status">
        <h2>{fmt(m.play.unreachableTitle, { site: m.sites[app.platform] })}</h2>
        <p>{m.play.unreachableBody}</p>
        <p>{m.play.unreachableRest}</p>
        <div><button class="btn md primary" bind:this={again} aria-busy={page === "trying"} onclick={() => app.tryAgain(ipc.playReload)}>{page === "trying" ? m.play.trying : m.play.tryAgain}</button></div>
      </div>
    {/if}
  </div>
</section>
