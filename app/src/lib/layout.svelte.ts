// Window-width dependent layout. Below RAIL_WIDTH the sidebar folds into an icon rail, so
// the board gets the room (design system, "Layout"); the CSS has the same breakpoint.

/** The narrowest window width with the full sidebar, in px. */
export const RAIL_WIDTH = 1200;

class Layout {
  /** The sidebar shows icons only: labels move into tooltips. */
  rail = $state(false);

  constructor() {
    if (typeof matchMedia !== "function") return;
    const query = matchMedia(`(max-width: ${RAIL_WIDTH - 1}px)`);
    this.rail = query.matches;
    query.addEventListener("change", (e) => (this.rail = e.matches));
  }
}

export const layout = new Layout();
