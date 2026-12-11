<script lang="ts">
  // A move-class symbol. Size from the design tokens (rem, so it follows the text size).
  import { badgeSvg, type MoveClass } from "../lib/board/badges";
  import { m } from "../lib/i18n";

  let { cls, size = "sm" }: { cls: MoveClass; size?: "sm" | "md" | "lg" | "xl" } = $props();
</script>

<svg class="badge badge-{size}" viewBox="0 0 20 20" role="img" aria-label={m.classes[cls]}>
  {@html badgeSvg(cls)}
</svg>

<style>
  .badge {
    flex: none;
    display: inline-block;
    vertical-align: middle;
  }
  .badge-sm {
    width: var(--badge-sm);
    height: var(--badge-sm);
  }
  .badge-md {
    width: var(--badge-md);
    height: var(--badge-md);
  }
  .badge-lg {
    width: var(--badge-lg);
    height: var(--badge-lg);
  }
  .badge-xl {
    width: var(--badge-xl);
    height: var(--badge-xl);
  }
</style>
