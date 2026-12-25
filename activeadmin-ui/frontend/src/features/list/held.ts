// Rows deleted but still to be taken back, which a list leaves out.
import type { List } from '../../api/api';

/** A page of a list without the rows held back to be deleted, and counted without them. */
export function withoutHeld(page: List | undefined, hidden: Set<string>): List | undefined {
  if (!page || hidden.size === 0) return page;
  const rows = page.rows.filter((row) => !hidden.has(String(row.id)));
  const removed = page.rows.length - rows.length;
  if (removed === 0) return page;
  return { ...page, rows, total: page.total === null ? null : Math.max(0, page.total - removed) };
}
