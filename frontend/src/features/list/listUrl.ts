// A list's search, filters, sorting and page live in the address, so a reload
// or a shared link shows the same thing.

import { href } from '../../app/route';

/** Where each resource's list was last left. */
const left: Record<string, string> = {};

/** The address to go back to that list. */
export const listPage = (resource: string) => left[resource] ?? href(resource);

/** What the address asks the list to show. */
export const readList = () => new URLSearchParams(location.search);

/** Put what the list shows in the address, without adding to the browser's history. */
export function writeList(resource: string, params: URLSearchParams) {
  const query = params.toString();
  left[resource] = `${href(resource)}${query ? `?${query}` : ''}`;
  history.replaceState(history.state, '', left[resource]);
}
