// The rating pool picked for a rating line (`source|time_class`), remembered across restarts
// (owner, 2026-12-18). A remembered pool without games any more falls back to the one played
// most lately; the filters leaving one pool override it without forgetting it.

export function loadPool(key: string): string | null {
  try {
    const v = localStorage.getItem(key);
    return v && /^[a-z]+\|[a-z]*$/.test(v) ? v : null;
  } catch {
    return null;
  }
}

export function savePool(key: string, pool: string): void {
  try {
    localStorage.setItem(key, pool);
  } catch {
    // Remembering is a convenience only.
  }
}
