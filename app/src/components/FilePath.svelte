<script lang="ts">
  // A file or folder path: a long one wraps after a separator (\ or /), never inside a name and
  // never right after the drive ("C:"); the full path is its tooltip. Copying gives the plain path.
  let { path, class: cls = "" }: { path: string; class?: string } = $props();

  /** The path cut after each separator, so the line can break there. */
  const parts = $derived.by(() => {
    const out: string[] = [];
    let part = "";
    for (const ch of path) {
      part += ch;
      if (ch === "\\" || ch === "/") {
        out.push(part);
        part = "";
      }
    }
    if (part) out.push(part);
    return out;
  });
</script>

<span class="file-path num {cls}" title={path}>{#each parts as part, i (i)}{part}<wbr />{/each}</span>
