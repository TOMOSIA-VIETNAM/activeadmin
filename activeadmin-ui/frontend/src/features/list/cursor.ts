// Lists paged by cursor: the server says where the pages next to this one
// start, instead of numbering them.
import type { List as Page } from '../../api/api';

/** A cursor, and the list it was taken from: the search, filters and order. */
export type Place = { cursor: string; list?: string };

export const START: Place = { cursor: '' };

/**
 * The cursor to ask for, or '' for the first page once the list is another one.
 * A place from the address says no list yet: it's of the one it opened with.
 */
export const cursorFor = (place: Place, list: string): string =>
  place.list === undefined || place.list === list ? place.cursor : '';

/**
 * The pages after `kept`, up to page `count`. Numbered pages are asked for at
 * once; pages found by cursor one after another, as each says where the next
 * one starts.
 */
export async function loadPages(
  kept: Page[],
  count: number,
  fetch: (page: number, cursor: string) => Promise<Page>,
): Promise<Page[]> {
  const fresh: Page[] = [];
  let last = kept[kept.length - 1];
  if (!last) {
    last = await fetch(1, '');
    fresh.push(last);
  }
  const held = kept.length + fresh.length;
  if (!last.cursors) {
    const rest = Array.from({ length: Math.max(0, count - held) }, (_, i) => fetch(held + i + 1, ''));
    return [...fresh, ...(await Promise.all(rest))];
  }
  for (let page = held + 1; page <= count && last.cursors?.next; page++) {
    last = await fetch(page, last.cursors.next);
    fresh.push(last);
  }
  return fresh;
}
