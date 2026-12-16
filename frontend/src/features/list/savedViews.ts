// Lists saved under a name: what a view keeps of the address, and what of it
// someone else may use.

import type { Resource } from '../../api/api';

/** A view as the server gives it. */
export type SavedView = {
  id: number | string;
  name: string;
  shared: boolean;
  /** Made by the signed-in user, who may then change or delete it. */
  mine: boolean;
  /** The list's address after the `?`. */
  query: string;
  columns: { hidden: string[]; order: string[] } | null;
};

/** What of the list's address a view keeps: all but the page. */
export function keptQuery(search: string): string {
  const params = new URLSearchParams(search);
  params.delete('page');
  return params.toString();
}

/**
 * `query` as this user may ask it. A view someone shared may filter, sort or
 * search by what this user can't see, or is on a tab they don't have; those
 * parts are left out rather than failing the list.
 */
export function usableQuery(query: string, resource: Pick<Resource, 'fields' | 'scopes' | 'trash' | 'page_sizes' | 'date_hierarchy'>): string {
  const field = (key: string) => resource.fields.find((f) => f.key === key);
  const kept = new URLSearchParams();
  for (const [name, value] of new URLSearchParams(query)) {
    if (name === 'q') kept.set(name, value);
    else if (name === 'per_page') {
      if (resource.page_sizes.includes(Number(value))) kept.set(name, value);
    } else if (name === 'scope') {
      if (resource.scopes.some((s) => s.key === value)) kept.set(name, value);
    } else if (name === 'date') {
      if (resource.date_hierarchy && /^\d{4}(-\d{2}){0,2}$/.test(value)) kept.set(name, value);
    } else if (name === 'trashed') {
      if (resource.trash) kept.set(name, value);
    } else if (name === 'sort') {
      const sorts = value.split(',').filter((part) => field(part.replace(/^-/, ''))?.sortable);
      if (sorts.length) kept.set(name, sorts.join(','));
    } else if (name.startsWith('s.')) {
      if (field(name.slice(2))?.searchable_individually) kept.set(name, value);
    } else if (name.startsWith('f.')) {
      if (field(name.slice(2).split('.')[0])?.filterable) kept.set(name, value);
    }
  }
  return kept.toString();
}
