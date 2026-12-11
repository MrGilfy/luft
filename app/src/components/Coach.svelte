<script lang="ts">
  // A coach's words: his portrait beside a speech bubble, his name at its top
  // (design system: Coach). One size everywhere. The portrait is Open Peeps (CC0), see THIRD-PARTY-NOTICES.md.
  import type { Snippet } from "svelte";
  import { m } from "../lib/i18n";

  let { quiet = false, children }: { quiet?: boolean; children: Snippet } = $props();
  const coach = m.coaches.burl;
</script>

<div class="coach" class:quiet>
  <span class="coach-portrait">
    <img src="{import.meta.env.BASE_URL}coaches/burl.svg" alt={coach.portrait} draggable="false" />
  </span>
  <div class="bubble">
    <span class="coach-name">{coach.name}</span>
    {@render children()}
  </div>
</div>
