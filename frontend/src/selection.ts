// Which rows of a list are picked. Whole rows are kept, not only their ids, so
// that what may be done to them is still known on another page.
import type { Id, Row } from './api';

/** The most the server acts on at once: `MAX_RECORDS` in `web/actions.rs`. */
export const MAX_PICKED = 500;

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
