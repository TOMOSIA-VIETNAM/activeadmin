// Which rows of a list are picked. Whole rows are kept, not only their ids, so
// that what may be done to them is still known on another page.
import type { Id, List, Row } from '../../api/api';

/** The most the server acts on at once: `MAX_RECORDS` in `web/actions.rs`. */
export const MAX_PICKED = 500;

/** The most an action that runs in the background acts on: `MOST_RECORDS_IN_BACKGROUND`. */
export const MAX_PICKED_IN_BACKGROUND = 10_000;

/** Pick or unpick `rows`, leaving the others as they are. */
export function pick(picked: Row[], rows: Row[], on: boolean): Row[] {
  const ids = new Set<Id>(rows.map((r) => r.id));
  const others = picked.filter((r) => !ids.has(r.id));
  return on ? [...others, ...rows] : others;
}

/**
 * The rows of the page a click covers: just the one clicked, or with `from`
 * (Shift held) every row between that one and it. Just the one clicked if
 * `from` is on another page.
 */
export function span(page: Row[], from: Id | undefined, clicked: Id): Row[] {
  const end = page.findIndex((r) => r.id === clicked);
  if (end < 0) return [];
  const found = page.findIndex((r) => r.id === from);
  const start = found < 0 ? end : found;
  return page.slice(Math.min(start, end), Math.max(start, end) + 1);
}

/** The same picks, with those on a newly loaded page as they are now. */
export function refresh(picked: Row[], page: Row[]): Row[] {
  const now = new Map(page.map((r) => [r.id, r]));
  return picked.map((r) => now.get(r.id) ?? r);
}

/** The most rows the server hands over in one page: `MAX_PER_PAGE`. */
export const PAGE_SIZE = 100;

/** Every row of a list, asking for one page after another. */
export async function everyRow(
  page: (number: number, cursor?: string) => Promise<List>,
  limit = MAX_PICKED,
): Promise<Row[]> {
  let all: Row[] = [];
  let cursor: string | undefined;
  for (let number = 1; ; number++) {
    const { rows, more, cursors } = await page(number, cursor);
    cursor = cursors?.next ?? undefined;
    // A row added meanwhile pushes others on to the next page: pick them once.
    all = pick(all, rows, true);
    if (!more || rows.length === 0 || all.length > limit) return all;
  }
}
