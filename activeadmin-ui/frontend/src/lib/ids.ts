// Record ids in addresses and lists. A string key may hold any character, so
// none goes into one as it is.

/** Path segments that are pages or endpoints of their own, as `src/id.rs` lists them. */
const RESERVED = new Set([
  'action', 'actions', 'bulk', 'bulk-delete', 'calendar', 'date_hierarchy', 'delete-impact', 'derive', 'export',
  'facets', 'fields', 'import', 'new', 'options', 'reorder', 'single', 'steps', 'summary', 'tree', 'uploads', 'views',
]);

const needsEscape = (id: string) => id === '.' || id === '..' || id.startsWith('~') || RESERVED.has(id);

/** An id as one segment of a path, encoded. */
export function segment(id: number | string): string {
  const text = String(id);
  return encodeURIComponent(needsEscape(text) ? `~${text}` : text);
}

/** The id a segment of the address holds. */
export function fromSegment(part: string): string {
  let text = part;
  try {
    text = decodeURIComponent(part);
  } catch {
    // Not one this panel wrote: the server won't find it.
  }
  return text.startsWith('~') && needsEscape(text.slice(1)) ? text.slice(1) : text;
}

/** One id among several separated by commas, as in a query parameter. */
export const listedId = (id: number | string) => String(id).replaceAll('%', '%25').replaceAll(',', '%2C');

export const unlistedId = (one: string) => one.replaceAll('%2C', ',').replaceAll('%25', '%');

export const joinIds = (ids: (number | string)[]) => ids.map(listedId).join(',');

export const splitIds = (text: string) => text.split(',').filter(Boolean).map(unlistedId);
