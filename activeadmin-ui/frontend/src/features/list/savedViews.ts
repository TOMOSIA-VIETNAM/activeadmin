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
  params.delete('cursor');
  return params.toString();
}

/**
 * `query` as this user may ask it. A view someone shared may filter, sort or
 * search by what this user can't see, or is on a tab they don't have; those
 * parts are left out rather than failing the list.
 */
export function usableQuery(
  query: string,
  resource: Pick<Resource, 'fields' | 'scopes' | 'trash' | 'page_sizes' | 'date_hierarchy'>
    & Partial<Pick<Resource, 'filters' | 'group_by' | 'grid' | 'map' | 'calendar' | 'kanban' | 'tree' | 'split_view' | 'timeline' | 'custom_views'>>
    & { dynamic_filters?: boolean },
): string {
  const field = (key: string) => resource.fields.find((f) => f.key === key);
  const kept = new URLSearchParams();
  const slots = new Map<number, { field?: string; op?: string; value?: string }>();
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
      const key = name.slice(2).split('.')[0];
      if (field(key)?.filterable || resource.filters?.some((filter) => filter.key === key)) kept.set(name, value);
    } else if (name === 'view') {
      const offered = { grid: resource.grid, map: resource.map, calendar: resource.calendar, kanban: resource.kanban,
        tree: resource.tree, split: resource.split_view, timeline: resource.timeline };
      if (value === 'table' || offered[value as keyof typeof offered]
        || resource.custom_views?.items.some((item) => item.key === value)) kept.set(name, value);
    } else if (name === 'group') {
      // Empty groups by nothing, which the list may not do on its own.
      if (value === '' || resource.group_by?.includes(value)) kept.set(name, value);
    } else if (resource.dynamic_filters) {
      const match = /^df\.(\d+)\.(field|op|value)$/.exec(name);
      if (!match) continue;
      const index = Number(match[1]);
      const slot = slots.get(index) ?? {};
      slot[match[2] as 'field' | 'op' | 'value'] = value;
      slots.set(index, slot);
    }
  }
  const ops = new Set(['contains', 'is', 'null', 'not_null', 'from', 'to']);
  let next = 0;
  for (const index of [...slots.keys()].sort((a, b) => a - b)) {
    const slot = slots.get(index);
    if (!slot?.field || !slot.op || !ops.has(slot.op) || !field(slot.field)?.filterable) continue;
    kept.set(`df.${next}.field`, slot.field);
    kept.set(`df.${next}.op`, slot.op);
    if (slot.value) kept.set(`df.${next}.value`, slot.value);
    next += 1;
  }
  return kept.toString();
}
