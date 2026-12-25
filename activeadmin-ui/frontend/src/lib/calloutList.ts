// Which callouts a page shows.
import type { Callout } from '../api/api';

/**
 * Of `all`, those to draw: not closed by the user (`closed` holds `scope:id`),
 * and, for those bound to records, only the ones `holding` lists. Above a list
 * there is no record, so those bound to records wait for a record's page.
 */
export function shown(all: Callout[], scope: string, closed: string[], holding?: string[]): Callout[] {
  return all.filter((c) => {
    if (c.dismissible && closed.includes(key(scope, c))) return false;
    return !c.on_record || (holding?.includes(c.id) ?? false);
  });
}

/** What a closed callout is remembered by: where it is, and what it says. */
export const key = (scope: string, c: Pick<Callout, 'id'>) => `${scope}:${c.id}`;
