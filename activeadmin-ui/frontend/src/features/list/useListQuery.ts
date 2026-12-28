import { useEffect, useMemo, useState } from 'react';
import { type AssociationAccess, type Resource } from '../../api/api';
import { writeConditions, needsValue, readConditions, sentValue, MAX_CONDITIONS, type DynamicCondition } from './dynamic';
import { edgeOfDay } from '../../lib/datetime';
import { t } from '../../lib/i18n';
import { readList, writeList } from './listUrl';
import { clicked, readOrder, writeOrder } from './sort';
import { groupedOrder } from './grouping';
import { appliedCount, changed, noted, shownOnly, type Values, waitsOf } from './filtering';
import { cursorFor, type Place, START } from './cursor';

/** Set when listing the rows that point at a record, on that record's page. */
export type Related = { url: string; key: string; from: string; id: string; parentLabel: string; trail: string[]; attachable?: boolean; can?: AssociationAccess };

/**
 * What the list asks for: its search, filters, sort, page, scope and layout, read from the address at the
 * start, and the ways to change them. It declares no effects; see `useQuerySync`.
 */
export function useListQuery(resource: Resource, related: Related | undefined) {
  // A list inside a record's page leaves the address to the record.
  const [start] = useState(() => (related ? new URLSearchParams() : readList()));
  const custom = resource.custom_views?.items ?? [];
  const defaultLayout = resource.custom_views?.default ?? (resource.tree?.default ? 'tree' : resource.split_view?.default ? 'split' : resource.map?.default ? 'map' : resource.grid?.default ? 'grid' : 'table');
  const [layout, setLayout] = useState(() => {
    const requested = start.get('view');
    return requested === 'table' || (requested === 'grid' && resource.grid) || (requested === 'map' && resource.map)
      || (requested === 'calendar' && resource.calendar) || (requested === 'kanban' && resource.kanban)
      || (requested === 'tree' && resource.tree)
      || (requested === 'split' && resource.split_view) || (requested === 'timeline' && resource.timeline)
      || custom.some((item) => item.key === requested)
      ? requested : defaultLayout;
  });
  // The column rows are grouped under; '' for none.
  const groupable = resource.group_by ?? [];
  const usualGroup = related ? '' : (resource.default_group ?? '');
  const [group, setGroup] = useState(() => {
    const asked = related ? null : start.get('group');
    return asked === '' || (asked !== null && groupable.includes(asked)) ? asked : usualGroup;
  });
  const tableGroup = layout === 'table' ? group : '';
  const showGroups = layout === 'table' && !related && groupable.length > 0;
  const [search, setSearch] = useState(start.get('q') ?? '');
  const [columnDraft, setColumnDraft] = useState<Values>(() => Object.fromEntries(
    resource.fields.filter((field) => field.searchable_individually)
      .flatMap(({ key }) => {
        const value = start.get(`s.${key}`)?.trim();
        return value ? [[key, value]] : [];
      }),
  ));
  const [query, setQuery] = useState({
    q: start.get('q') ?? '',
    columnSearch: columnDraft,
    page: Number(start.get('page')) || 1,
    sort: writeOrder(readOrder(start.get('sort') ?? '', start.get('dir') ?? '')),
    per_page: start.get('per_page') ?? String(resource.per_page),
  });
  // Where a list paged by cursor is, in place of a page number.
  const [place, setPlace] = useState<Place>(() => ({ cursor: start.get('cursor') ?? '' }));
  const [trashed, setTrashed] = useState(resource.trash && start.get('trashed') === '1');
  const offerSplit = !!resource.split_view && !related && !trashed;
  const split = offerSplit && layout === 'split';
  const offerTimeline = !!resource.timeline && !related && !trashed;
  const timeline = offerTimeline && layout === 'timeline';
  const infinite = !!resource.infinite_scroll || timeline;
  const offerKanban = !!resource.kanban && !related && !trashed;
  const board = offerKanban && layout === 'kanban';
  const offerCalendar = !!resource.calendar && !related && !trashed;
  const calendar = offerCalendar && layout === 'calendar';
  const offerTree = !!resource.tree && !related && !trashed;
  // The year, month or day a list with a date bar is narrowed to.
  const [date, setDate] = useState(() => (resource.date_hierarchy ? (start.get('date') ?? '') : ''));
  // What the filters are set to before being touched; the trash shows everything.
  const usualFilters = (inTrash: boolean): Values => {
    if (inTrash) return {};
    const fields = resource.fields
      .filter((f) => f.filterable && f.key !== related?.key)
      .map((f) => [f.key, f.filter_default] as const);
    const own = resource.filters.map((f) => [f.key, f.default] as const);
    return Object.fromEntries([...fields, ...own].filter((one): one is [string, string] => one[1] !== null));
  };
  // A filter that waits on another one that isn't set is not there, so it
  // holds no value.
  const waits = useMemo(() => waitsOf(resource.fields, resource.filters), [resource]);
  const [filters, setShownFilters] = useState<Values>(() => shownOnly(waits, {
    // A link from a count asks for no defaults, to show what was counted.
    ...(start.get('defaults') === '0' ? {} : usualFilters(trashed)),
    ...Object.fromEntries(
      [...start].filter(([key]) => key.startsWith('f.')).map(([key, value]) => [key.slice(2), value]),
    ),
  }));
  const setFilters = (next: Values | ((current: Values) => Values)) =>
    setShownFilters((current) => shownOnly(waits, typeof next === 'function' ? next(current) : next));
  const [conditions, setConditions] = useState<DynamicCondition[]>(() =>
    resource.dynamic_filters ? readConditions(start) : [],
  );
  // The tab a list opens on; the trash shows everything.
  const usualScope = (inTrash: boolean) => (inTrash ? '' : (resource.default_scope ?? ''));
  const [scope, setScope] = useState(() => {
    const asked = start.get('scope');
    // With no "All" tab, asking for everything gets the usual one.
    return asked === null || (asked === '' && resource.without_all) ? usualScope(trashed) : asked;
  });

  const searchable = resource.searches;
  const filterable = resource.fields.filter((f) => f.filterable && f.key !== related?.key);
  const narrowed = scope !== usualScope(trashed) || query.q !== '' || Object.values(query.columnSearch).some(Boolean) || Object.values(filters).some(Boolean);

  // A tree shows every record in its place; what narrows or reorders them
  // lists the matches flat.
  const tree = offerTree && layout === 'tree';
  const treeView = tree && !query.q && !query.sort && !date && !conditions.length &&
    !Object.values(query.columnSearch).some(Boolean) && !Object.values(filters).some(Boolean);

  /** What the list is showing, as the API's query parameters. */
  const params = () => {
    const { columnSearch, ...list } = query;
    const all = new URLSearchParams({ ...list, page: String(list.page) });
    for (const [key, value] of Object.entries(columnSearch)) all.set(`s.${key}`, value);
    if (tableGroup) all.set('sort', writeOrder(groupedOrder(tableGroup, query.sort ? readOrder(query.sort) : resource.sort)));
    if (timeline) all.set('view', 'timeline');
    for (const [key, value] of Object.entries(filters)) {
      if (!value) continue;
      const [column, end] = key.split('.');
      const time = resource.fields.some((f) => f.key === column && f.kind === 'datetime');
      // The days picked are the user's own, so send when they start and end.
      const sent = time && end
        ? edgeOfDay(value, end === 'to' ? 'to' : 'from')
        : value;
      all.set(`f.${key}`, sent);
    }
    writeConditions(all, conditions, (condition) => {
      const field = resource.fields.find((item) => item.key === condition.field);
      return sentValue(condition, field?.kind, edgeOfDay);
    });
    if (scope) all.set('scope', scope);
    if (trashed) all.set('trashed', '1');
    if (date) all.set('date', date);
    return all;
  };

  // Another search, filter or order starts from the first page again.
  const listOf = () => {
    const asked = params();
    asked.delete('page');
    return asked.toString();
  };
  const list = listOf();
  if (place.cursor && place.list !== list) {
    setPlace(place.list === undefined ? { ...place, list } : START);
  }
  // Rows loaded one after another start at the first: no cursor places them.
  const cursor = infinite ? '' : cursorFor(place, list);
  const goTo = (next: string) => setPlace({ cursor: next, list });

  /** The same, as the address writes it. */
  const address = () => {
    // Only what differs from how the list starts, to keep the address short.
    const kept = new URLSearchParams();
    if (query.q) kept.set('q', query.q);
    if ((resource.grid || resource.map || resource.kanban || resource.calendar || resource.split_view || resource.timeline || resource.tree || custom.length) && layout && layout !== defaultLayout) kept.set('view', layout);
    for (const [key, value] of Object.entries(query.columnSearch)) kept.set(`s.${key}`, value);
    if (query.sort) kept.set('sort', query.sort);
    if (group !== usualGroup) kept.set('group', group);
    if (query.page > 1) kept.set('page', String(query.page));
    if (cursor) kept.set('cursor', cursor);
    if (query.per_page !== String(resource.per_page)) kept.set('per_page', query.per_page);
    if (scope !== usualScope(trashed)) kept.set('scope', scope);
    if (trashed) kept.set('trashed', '1');
    if (date) kept.set('date', date);
    for (const [key, value] of noted(waits, filters, usualFilters(trashed))) kept.set(`f.${key}`, value);
    writeConditions(kept, conditions, (condition) => (needsValue(condition.op) ? condition.value : ''));
    return kept;
  };

  // Until a column is clicked, the list is in the resource's own order.
  // Searched with an engine, the rows follow no column until one is chosen.
  const byRank = resource.ranked && query.q.trim() !== '';
  const order = query.sort ? readOrder(query.sort) : byRank ? [] : resource.sort;
  const sortable = (key: string) => resource.fields.some((f) => f.key === key && f.sortable);

  const sortBy = (key: string, adding: boolean) => {
    // The server only takes sortable columns, so build on those.
    const next = clicked(order.filter((o) => sortable(o.key)), key, adding);
    setQuery((c) => ({ ...c, page: 1, sort: writeOrder(next) }));
  };

  const removeFilters = (keys: string[]) => {
    setFilters((c) => ({ ...c, ...Object.fromEntries(keys.map((key) => [key, ''])) }));
    setQuery((c) => ({ ...c, page: 1 }));
  };
  const clearAppliedFilters = () => {
    setFilters({});
    setConditions([]);
    setQuery((c) => ({ ...c, page: 1 }));
  };
  const addCondition = (condition: DynamicCondition) => {
    setConditions((now) => (now.length >= MAX_CONDITIONS ? now : [...now, condition]));
    setQuery((c) => ({ ...c, page: 1 }));
  };
  const removeCondition = (index: number) => {
    setConditions((now) => now.filter((_, at) => at !== index));
    setQuery((c) => ({ ...c, page: 1 }));
  };

  const showDate = (next: string) => {
    if (next === date) return;
    setDate(next);
    setQuery((c) => ({ ...c, page: 1 }));
  };

  /** What narrows the list apart from the date, for the date bar to offer what is left. */
  const apartFromDate = () => {
    const rest = params();
    for (const key of ['page', 'per_page', 'sort', 'date']) rest.delete(key);
    return rest.toString();
  };

  const clearFilters = () => {
    setSearch('');
    setColumnDraft({});
    setFilters({});
    setConditions([]);
    setDate('');
    setScope(usualScope(trashed));
    setQuery((c) => ({ ...c, q: '', columnSearch: {}, page: 1 }));
  };

  const offerGrid = !!resource.grid && !related && !trashed;
  const offerMap = !!resource.map && !related && !trashed;
  const grid = offerGrid && layout === 'grid';
  const mapView = offerMap && layout === 'map';
  const layouts = [{ key: 'table', label: t('list.view_table') }];
  if (offerSplit) layouts.push({ key: 'split', label: t('split_view.title') });
  if (offerTimeline) layouts.push({ key: 'timeline', label: t('timeline_view.title') });
  if (offerGrid) layouts.push({ key: 'grid', label: t('list.view_grid') });
  if (offerMap) layouts.push({ key: 'map', label: t('list.view_map') });
  if (offerCalendar) layouts.push({ key: 'calendar', label: t('calendar_view.title') });
  if (offerKanban) layouts.push({ key: 'kanban', label: t('kanban.title') });
  if (offerTree) layouts.push({ key: 'tree', label: t('tree.title') });
  if (!related && !trashed) layouts.push(...custom);
  const customView = !related && !trashed && custom.find((item) => item.key === layout);
  const applied = appliedCount(filters) + conditions.length;

  return {
    layout, setLayout, groupable, group, setGroup, tableGroup, showGroups, search, setSearch, columnDraft,
    setColumnDraft, query, setQuery, setPlace, trashed, setTrashed, offerSplit, split, offerTimeline, timeline,
    infinite, board, calendar, date, usualFilters, waits, filters, setFilters, conditions, usualScope, scope,
    setScope, searchable, filterable, narrowed, tree, treeView, params, cursor, goTo, address, order, sortBy,
    removeFilters, clearAppliedFilters, addCondition, removeCondition, showDate, apartFromDate, clearFilters,
    grid, mapView, layouts, customView, applied,
  };
}

/** Search once typing pauses, and keep the address saying what the list shows. */
export function useQuerySync(resource: Resource, related: Related | undefined, listQuery: ReturnType<typeof useListQuery>) {
  const {
    layout, group, search, columnDraft, query, setQuery, trashed, date, filters, conditions, scope, cursor,
    address,
  } = listQuery;

  // Wait for a pause in typing before searching.
  useEffect(() => {
    const timer = setTimeout(
      () => setQuery((current) => {
        const columnSearch = Object.fromEntries(Object.entries(columnDraft)
          .map(([key, value]) => [key, value.trim()] as const).filter(([, value]) => value));
        if (current.q === search && changed(columnSearch, current.columnSearch).length === 0) return current;
        return { ...current, q: search, columnSearch, page: 1 };
      }),
      300,
    );
    return () => clearTimeout(timer);
  }, [search, columnDraft]);

  useEffect(() => {
    if (!related) writeList(resource.name, address());
  }, [query, filters, conditions, scope, trashed, date, layout, group, cursor]);
}

/** The filter box's values, which wait to be applied when the resource says so. */
export function useFilterDraft(resource: Resource, listQuery: ReturnType<typeof useListQuery>) {
  const { waits, filters, setFilters, setQuery } = listQuery;

  // What is being set in the filter box, which is what is applied unless they wait to be.
  const [draft, setDraft] = useState(filters);
  useEffect(() => setDraft(filters), [filters]);
  const filterBy = (key: string, value: string) => {
    if (resource.defer_filters) return setDraft((c) => shownOnly(waits, { ...c, [key]: value }));
    setFilters((c) => ({ ...c, [key]: value }));
    setQuery((c) => ({ ...c, page: 1 }));
  };
  const applyFilters = () => {
    setFilters(draft);
    setQuery((c) => ({ ...c, page: 1 }));
  };

  return { draft, filterBy, applyFilters };
}
