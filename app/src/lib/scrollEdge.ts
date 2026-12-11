// Scroll areas: no fade over the content. Once an area is scrolled, a hairline appears at its
// top edge (`.scroll-edge` in design/system/components.css); this only says whether it is.

/** Marks `node` with `data-scrolled` while it is scrolled down, and keeps `--head-h` (the height
 *  of a sticky `thead` inside) current, so a current item can stay clear of the column heads. */
export function scrollEdge(node: HTMLElement) {
  let frame = 0;
  const update = () => {
    frame = 0;
    const scrolled = node.scrollTop > 1;
    if ((node.dataset.scrolled === "") !== scrolled) {
      if (scrolled) node.dataset.scrolled = "";
      else delete node.dataset.scrolled;
    }
    const head = node.querySelector<HTMLElement>("thead");
    const h = `${head?.offsetHeight ?? 0}px`;
    if (node.style.getPropertyValue("--head-h") !== h) node.style.setProperty("--head-h", h);
  };
  const soon = () => {
    if (!frame) frame = requestAnimationFrame(update);
  };
  node.classList.add("scroll-edge");
  node.addEventListener("scroll", soon, { passive: true });
  const resized = new ResizeObserver(soon);
  resized.observe(node);
  const changed = new MutationObserver(soon);
  changed.observe(node, { childList: true, subtree: true });
  update();
  return {
    destroy() {
      if (frame) cancelAnimationFrame(frame);
      node.removeEventListener("scroll", soon);
      resized.disconnect();
      changed.disconnect();
    },
  };
}
