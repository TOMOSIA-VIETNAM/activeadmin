// Going through a list's records one by one. The page of the list last seen is
// remembered, so a record's page knows what comes before and after it.
import type { Id, List } from '../../api/api';
import { panelStorageKey } from '../../lib/panelPath.ts';

export type Trail = {
  /** What the list asked the API for, apart from the page. */
  query: string;
  /** The same as the panel's address writes it. */
  address: string;
  page: number;
  perPage: number;
  total: number | null;
  /** Whether there are pages after this one. */
  more: boolean;
  /** On a list paged by cursor, which numbers no pages. */
  cursors?: List['cursors'];
  /** The records of that page, in order. */
  ids: Id[];
};

const KEY = 'activeadmin.trail.';

export const remember = (resource: string, trail: Trail) =>
  sessionStorage.setItem(panelStorageKey(KEY + resource), JSON.stringify(trail));

export function recall(resource: string): Trail | undefined {
  const kept = sessionStorage.getItem(panelStorageKey(KEY + resource));
  return kept ? (JSON.parse(kept) as Trail) : undefined;
}

export const forgetTrails = () =>
  Object.keys(sessionStorage)
    .filter((key) => key.startsWith(panelStorageKey(KEY)))
    .forEach((key) => sessionStorage.removeItem(key));

/** Where to go: a record, or the list's page to look on. */
export type Step = { id: Id } | { page: number } | { cursor: string } | undefined;

/**
 * `id` as the address has it. Nothing if it isn't on the remembered page. A
 * list paged by cursor gives no position.
 */
export function around(trail: Trail, id: string): { position?: number; before: Step; after: Step } | undefined {
  const at = trail.ids.findIndex((other) => String(other) === id);
  if (at < 0) return undefined;
  const { cursors } = trail;
  const previousPage: Step = cursors
    ? cursors.previous ? { cursor: cursors.previous } : undefined
    : trail.page > 1 ? { page: trail.page - 1 } : undefined;
  const nextPage: Step = cursors
    ? cursors.next ? { cursor: cursors.next } : undefined
    : trail.more ? { page: trail.page } : undefined;
  return {
    position: cursors ? undefined : (trail.page - 1) * trail.perPage + at + 1,
    before: at > 0 ? { id: trail.ids[at - 1] } : previousPage,
    after: at < trail.ids.length - 1 ? { id: trail.ids[at + 1] } : nextPage,
  };
}

/**
 * The record after `id`, the last of the remembered page, given that page as
 * it is now. `id` may have left the list since, say by being published out of a
 * filter, and others moved up into the page.
 */
export function movedUp(trail: Trail, id: string, now: Id[]): Id | undefined {
  const at = now.findIndex((other) => String(other) === id);
  if (at >= 0) return now[at + 1];
  return now.find((other) => !trail.ids.includes(other));
}
