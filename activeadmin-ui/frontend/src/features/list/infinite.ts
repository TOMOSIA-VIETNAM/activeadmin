import type { List as Page } from '../../api/api';

/** The pages from the first to the one asked for, kept to load only what's new. */
export type Grown = { key: string; pages: Page[] };

/** The pages already held for this list that still count, up to the one before `page`. */
export function heldPages(grown: Grown | undefined, key: string, page: number): Page[] {
  return grown?.key === key ? grown.pages.slice(0, page - 1) : [];
}

/**
 * The pages one under another as a single list, taking what's said of the
 * whole (total, whether more follow, cards) from the last page loaded.
 */
export function joinPages(pages: Page[]): Page {
  const last = pages[pages.length - 1];
  return { ...last, rows: pages.flatMap((page) => page.rows) };
}
