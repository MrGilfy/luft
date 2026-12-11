<script lang="ts">
  // The update hint in the sidebar, above Settings (Windows only, see lib/update.svelte.ts):
  // the new version, a link to its release page and × to hide it until the next version. In the
  // icon rail the arrow is the link and the title moves into its tooltip.
  import CircleArrowUp from "@lucide/svelte/icons/circle-arrow-up";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import X from "@lucide/svelte/icons/x";
  import { fmt, m } from "../lib/i18n";
  import { layout } from "../lib/layout.svelte";
  import { update } from "../lib/update.svelte";

  const info = $derived(update.hint);
  const title = $derived(info ? fmt(m.update.available, { version: info.version }) : "");
  // The title's text around the version, so the version can be drawn in the accent.
  const [before, after] = m.update.available.split("{version}");
</script>

{#if info}
  <section class="update" aria-label={m.update.label}>
    <div class="u-head"><span class="u-title">{before}<span class="num">{info.version}</span>{after}</span></div>
    <div class="u-foot">
      <button
        class="u-link"
        aria-label={layout.rail ? `${title}. ${m.update.releaseTip}` : undefined}
        title={layout.rail ? `${title}\n${m.update.releaseTip}` : m.update.releaseTip}
        onclick={() => update.open()}
      >
        <CircleArrowUp class="u-rail-icon" size={18} strokeWidth={1.75} aria-hidden="true" />
        <span class="u-label">{m.update.releasePage}</span>
        <ExternalLink class="u-ext" size={13} strokeWidth={2} aria-hidden="true" />
      </button>
      <button class="btn icon-sm" title={m.update.hide} aria-label={m.update.hide} onclick={() => update.dismiss()}>
        <X size={14} strokeWidth={2} aria-hidden="true" />
      </button>
    </div>
  </section>
{/if}
