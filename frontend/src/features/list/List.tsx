import Kanban from './Kanban';
import KeyHint from '../../components/KeyHint';
import { type ChangeEvent, lazy, Suspense, useEffect, useEffectEvent, useId, useMemo, useRef, useState } from 'react';
import PageTitle from '../../components/PageTitle';
import useConfirm from '../../components/useConfirm';
import Actions, { actionsOn } from '../actions/Actions';
import FilterChips from './FilterChips';
import Heading from './Heading';
import { type Grown, heldPages, joinPages } from './infinite';
import { cursorFor, loadPages, type Place, START } from './cursor';
import Pager from './Pager';
import Rows from './Rows';
import ListSkeleton from './ListSkeleton';
import CustomListView from './CustomListView';
import { cardColumns, useWideList } from './layout';
import Icon from '../../components/Icon';
import BulkDelete from './BulkDelete';
import ExportDialog from './ExportDialog';
import ImportDialog from './ImportDialog';
import Distribution from './Distribution';
import { withoutHeld } from './held';
import { holdDelete } from './holdDelete';
import { deleteImpact } from './deleteImpact';
import { hiddenIds, useHeld, useSettled } from '../../lib/undo';
import BulkEdit from './BulkEdit';
import AttachDialog from './AttachDialog';
import { remember } from './browse';
import { type NoticeContent, ApiError, endpoint, type AssociationAccess, type List as Page, request, type Resource, type Row, type Id, titleOf } from '../../api/api';
import Callouts from '../../components/Callouts';
import Filters from './Filters';
import DynamicFilters from './DynamicFilters';
import { conditionPhrase, needsValue, readConditions, sentValue, writeConditions, MAX_CONDITIONS, type DynamicCondition } from './dynamic';
import { facetSearch, type FacetCounts } from './facets';
import { edgeOfDay } from '../../lib/datetime';
import { recordMessage, t } from '../../lib/i18n';
import { recordFailure } from '../record/recordFailure';
import { readList, writeList } from './listUrl';
import { useListScroll } from './useListScroll';
import Notice from '../../components/Notice';
import Scopes from './Scopes';
import DateHierarchy from './DateHierarchy';
import TrashButtons from './TrashButtons';
import { href, mayLeave } from '../../app/route';
import { clicked, readOrder, writeOrder } from './sort';
import { groupedOrder } from './grouping';
import { appliedCount, changed, noted, shownOnly, type Values, waitsOf } from './filtering';
import { useJobsSettled } from '../../lib/jobs';
import Slots from '../slots/Slots';
import UpdatesBar from '../realtime/UpdatesBar';
import { useRealtime } from '../realtime/useRealtime';
import { everyRow, MAX_PICKED, MAX_PICKED_IN_BACKGROUND, PAGE_SIZE, pick, refresh, span } from './selection';
import { ResourceCards } from '../dashboard/Dashboard';
import { CreateRecordDialog } from '../record/Form';
import SplitList from './SplitList';
import ListTimeline from './ListTimeline';
import ColumnsMenu from './ColumnsMenu';
import ViewsMenu from './ViewsMenu';
import { type Chosen, choosable, recallChosen, rememberChosen, shownColumns } from './chosenColumns';
import { segment } from '../../lib/ids.ts';

const ListCalendar = lazy(() => import('./ListCalendar'));
const ListMap = lazy(() => import('./ListMap'));
const TreeView = lazy(() => import('./TreeView'));

type Props = {
  resource: Resource;
  resources: Resource[];
  headingInPanel?: boolean;
  onError: (e: unknown) => void;
  /** Set when listing the rows that point at a record, on that record's page. */
  related?: { url: string; key: string; from: string; id: string; parentLabel: string; trail: string[]; attachable?: boolean; can?: AssociationAccess };
};

/** Where the bar for picked rows goes on a narrow screen. */
const PHONE_DOCK = 'max-sm:fixed max-sm:inset-x-0 max-sm:bottom-0 max-sm:z-20 max-sm:border-t max-sm:shadow-lg';

export default function List({ resource, resources, onError, related, headingInPanel }: Props) {
  const [loaded, setData] = useState<Page>();
  const [reordering, setReordering] = useState(false);
  // With infinite scroll, the pages loaded so far, so a new one is all that's fetched.
  const grown = useRef<Grown | undefined>(undefined);
  const [facetResult, setFacetResult] = useState<{ key: string; counts: FacetCounts }>();
  const [distribution, setDistribution] = useState<string>();
  // Rows deleted but still to be taken back aren't shown, nor counted.
  const held = useHeld();
  const hidden = useMemo(() => hiddenIds(held, resource.name), [held, resource.name]);
  const data = useMemo(() => withoutHeld(loaded, hidden), [loaded, hidden]);
  const [loading, setLoading] = useState(true);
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
  useListScroll(!related && infinite, !!data && !loading);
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
  const [version, setVersion] = useState(0);
  const [calendarRefreshes, setCalendarRefreshes] = useState(0);
  // A job that stopped has likely changed what's listed.
  const jobsSettled = useJobsSettled();
  const seenSettled = useRef(jobsSettled);
  useEffect(() => {
    if (seenSettled.current === jobsSettled) return;
    seenSettled.current = jobsSettled;
    setVersion((v) => v + 1);
  }, [jobsSettled]);
  // A held delete went through (or failed): load what is really there.
  const settled = useSettled();
  const settledSeen = useRef(settled);
  useEffect(() => {
    if (settled === settledSeen.current) return;
    settledSeen.current = settled;
    setVersion((v) => v + 1);
  }, [settled]);
  // The chosen rows, from whichever pages they were chosen on.
  const [picked, setPicked] = useState<Row[]>([]);
  /** The row clicked last, where a Shift+click starts from. */
  const anchor = useRef<Id>(undefined);
  const selected = picked.map((r) => r.id);
  // Whether all the matching rows are being fetched, to be picked.
  const [gathering, setGathering] = useState(false);
  // How many matching rows were found when last gathering them all.
  const [found, setFound] = useState<number>();
  // Goes up when the list changes what it lists, which drops the picks.
  const listing = useRef(0);
  const [notice, setNotice] = useState<{ message: NoticeContent; revision: number }>({ message: '', revision: 0 });
  const say = (message: NoticeContent) => setNotice(({ revision }) => ({ message, revision: revision + 1 }));
  const [unfolded, setUnfolded] = useState(false);
  const filterPanelId = useId();
  const table = useRef<HTMLDivElement>(null);
  const interval = resource.refresh_every_ms;
  const [refreshStatus, setRefreshStatus] = useState<'on' | 'failed' | 'blocked'>('on');
  const canRefresh = useEffectEvent(() => {
    const focused = document.activeElement;
    const selection = document.getSelection();
    return !document.hidden &&
      !!table.current?.getClientRects().length &&
      !gathering &&
      !document.querySelector('dialog[open]') &&
      !table.current.querySelector('[data-inline-editing], [aria-busy="true"]') &&
      !(focused && table.current.contains(focused) &&
        focused.matches('input:not([type=checkbox]):not([type=radio]), select, textarea, [contenteditable=true]')) &&
      !(selection?.anchorNode && !selection.isCollapsed && table.current.contains(selection.anchorNode));
  });

  const [columnChoice, setColumnChoice] = useState(() => recallChosen(resource.name));
  const chooseColumns = (next: Chosen | undefined) => {
    setColumnChoice(next);
    rememberChosen(resource.name, next);
  };
  // The foreign key would repeat the same record on every row.
  // The `id` field, declared so it can be typed, has the identifier column.
  const indexColumns = resource.fields.filter((f) => f.on_index && f.kind !== 'heading' && f.key !== 'id' && f.key !== related?.key);
  const scopedColumns = resource.scopes.find((tab) => tab.key === scope)?.columns;
  // A view with columns of its own is the app's choice; otherwise the user's.
  const mayChoose = !related && !scopedColumns && choosable(indexColumns, resource);
  const columns = scopedColumns ? cardColumns(indexColumns, scopedColumns) : mayChoose ? shownColumns(indexColumns, columnChoice, resource) : indexColumns;
  const showIdentifier = scopedColumns?.includes('id') ?? true;
  const noColumns = scopedColumns !== undefined && !showIdentifier && columns.length === 0;
  const searchable = resource.searches;
  const filterable = resource.fields.filter((f) => f.filterable && f.key !== related?.key);
  const narrowed = scope !== usualScope(trashed) || query.q !== '' || Object.values(query.columnSearch).some(Boolean) || Object.values(filters).some(Boolean);
  const base = href(resource.name);
  // A new related record needs the form to take the foreign key.
  const permitted = (action: keyof AssociationAccess) => related?.can?.[action] !== false;
  const canAdd =
    !trashed &&
    resource.can.create &&
    permitted('create') &&
    (!related || resource.fields.some((f) => f.key === related.key && f.on_form && !f.readonly));
  const [creating, setCreating] = useState(false);
  const create = canAdd && (related ? (
    <button type="button" onClick={() => setCreating(true)} className="btn-primary">
      <Icon name="plus" />{t('actions.new')}
    </button>
  ) : (
    <a data-hotkey="create" href={`${base}/new`} className="btn-primary">
      <Icon name="plus" />{t('actions.new')} <KeyHint action="create" />
    </a>
  ));
  // What can be done with what's in the trash.
  const mayDestroy = permitted('destroy');
  const canDelete = resource.can.delete && mayDestroy;
  const bin = { restore: resource.can.update, delete: canDelete };
  const bulk = resource.bulk.length > 0;
  const parent = related && { resource: related.from, id: related.id, key: related.key };
  // A tree shows every record in its place; what narrows or reorders them
  // lists the matches flat.
  const tree = offerTree && layout === 'tree';
  const treeView = tree && !query.q && !query.sort && !date && !conditions.length &&
    !Object.values(query.columnSearch).some(Boolean) && !Object.values(filters).some(Boolean);
  const selectable = !board && !calendar && !split && !timeline && !treeView && (trashed ? bin.restore || bin.delete : bulk || canDelete || actionsOn(resource, 'index', parent).length > 0);
  const rows = data?.rows ?? [];
  // Someone else changed something since the rows were asked for. They are
  // not moved until the user says so.
  const [outdated, setOutdated] = useState(false);
  const heard = useRef(0);
  // When the rows shown were asked for.
  const asOf = useRef(0);
  useRealtime(resource.name, data && rows.map((row) => row.id), () => {
    heard.current++;
    setOutdated(true);
  }, asOf);
  // Actions that would run on at least one of the selected rows, if rows differ.
  const judged = picked.filter((r) => r._can);
  const runnable = judged.length > 0 ? judged.flatMap((r) => r._can!.actions) : undefined;
  const allSelected = rows.length > 0 && rows.every((r) => selected.includes(r.id));
  // The trash is worked through one record at a time, so it has no limit.
  // Only actions that run in the background take more than `MAX_PICKED`.
  const reach = !trashed && resource.actions.some((a) => a.background && !a.standalone) ? MAX_PICKED_IN_BACKGROUND : MAX_PICKED;
  const tooMany = !trashed && picked.length > reach;
  const many = !trashed && picked.length > MAX_PICKED;
  // With the whole page picked, the rest may be wanted too.
  // Uncounted lists only say how many match once they've all been asked for.
  const matching = data?.total ?? found;
  const offerAll =
    allSelected && !!data && (data.page > 1 || data.more || !!data.cursors?.previous) &&
    (matching === undefined || picked.length < matching);
  // Some of what's picked is out of sight.
  const unseen = picked.some((p) => !rows.some((r) => r.id === p.id));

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

  const chartField = hidden.size ? undefined : columns.find((field) => field.key === distribution && field.summarizable);
  const chartUrl = chartField && `${related?.url ?? endpoint(resource)}/summary/${encodeURIComponent(chartField.key)}?${params()}`;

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

  useEffect(() => {
    if (!related) writeList(resource.name, address());
  }, [query, filters, conditions, scope, trashed, date, layout, group, cursor]);

  useEffect(() => {
    let stale = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let displayedPage = data?.page;
    const asked = params();
    const facetKey = facetSearch(asked);
    const hasFacets = filterable.some((field) => field.facets);
    const base = related?.url ?? endpoint(resource);
    if (!related) asked.set('cards', '1');
    if (columns.some((field) => field.summaries?.length)) asked.set('summaries', '1');
    if (cursor) asked.set('cursor', cursor);
    const url = `${base}?${asked}`;
    asked.delete('cursor');
    asked.delete('cards');
    asked.delete('summaries');
    const shown = address().toString();
    asked.delete('page');
    const listKey = `${version}:${asked}`;
    const pageUrl = (n: number, next: string) => {
      const numbered = url.replace(/([?&])page=\d+/, `$1page=${n}`);
      return next ? `${numbered}&cursor=${next}` : numbered;
    };
    setRefreshStatus('on');

    const load = async (background: boolean) => {
      let denied = false;
      try {
        if (background && !canRefresh()) return;
        const before = heard.current;
        const started = performance.now();
        // Alongside the list, so the counts are ready when it is. A failure
        // here is reported only once the list itself has loaded.
        const facetTask = hasFacets
          ? request<FacetCounts>(`${base}/facets${facetKey ? `?${facetKey}` : ''}`).then(
              (counts) => ({ counts }) as const,
              (error: unknown) => ({ error }) as const,
            )
          : undefined;
        let next: Page;
        let lastRows: number;
        if (infinite && query.page > 1) {
          const kept = background ? [] : heldPages(grown.current, listKey, query.page);
          const fresh = await loadPages(kept, query.page, (n, next) => request<Page>(pageUrl(n, next)));
          const pages = [...kept, ...fresh];
          lastRows = pages[pages.length - 1].rows.length;
          next = joinPages(pages);
          if (!stale) grown.current = { key: listKey, pages };
        } else {
          next = await request<Page>(url);
          lastRows = next.rows.length;
          if (infinite && !stale) grown.current = { key: listKey, pages: [next] };
        }
        // An older response or a refresh arriving during editing can't replace the list.
        if (stale || (background && !canRefresh())) return;
        setRefreshStatus('on');
        // Nothing is left where the cursor points.
        if (lastRows === 0 && cursor) {
          setPlace(START);
          return;
        }
        if (lastRows === 0 && next.page > 1) {
          // Uncounted, the last page is unknown: step back if this one emptied.
          const back = next.total_pages ?? (displayedPage === next.page ? next.page - 1 : 1);
          setQuery((c) => ({ ...c, page: back }));
          return;
        }
        displayedPage = next.page;
        asOf.current = started;
        setData(next);
        if (heard.current === before) setOutdated(false);
        if (background && (resource.calendar || resource.tree)) setCalendarRefreshes((value) => value + 1);
        setPicked((chosen) => refresh(chosen, next.rows));
        // For going through these from a record's page.
        if (!related) {
          remember(resource.name, {
            query: cursor ? `${asked}&cursor=${cursor}` : asked.toString(),
            // Rows loaded one after another start at the first: none before.
            cursors: next.cursors && (infinite ? { ...next.cursors, previous: null } : next.cursors),
            address: shown,
            // Rows loaded one page after another are one long page to step through.
            page: infinite ? 1 : next.page,
            perPage: infinite ? next.rows.length : Number(query.per_page),
            total: next.total,
            more: next.more,
            ids: next.rows.map((r) => r.id),
          });
        }
        if (facetTask) {
          void facetTask.then((outcome) => {
            if (stale) return;
            if ('counts' in outcome) setFacetResult({ key: facetKey, counts: outcome.counts });
            else onError(outcome.error);
          });
        }
      } catch (error) {
        if (stale) return;
        // A link to a page that is no longer one: show the first instead.
        if (cursor && error instanceof ApiError && error.fields.cursor) {
          setPlace(START);
          return;
        }
        denied = error instanceof ApiError && [401, 403, 404].includes(error.status);
        if (background && !denied) {
          setRefreshStatus('failed');
        } else {
          if (background && denied) {
            setRefreshStatus('blocked');
            setData(undefined);
            setPicked([]);
          }
          onError(error);
        }
      } finally {
        if (!stale && !background) setLoading(false);
        // Wait after the response so a slow request can't overlap another refresh.
        if (!stale && !denied && interval) timer = setTimeout(() => void load(true), interval);
      }
    };

    setLoading(true);
    void load(false);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [query, filters, conditions, scope, trashed, date, version, interval, related?.url, tableGroup, timeline, infinite, cursor]);

  // Picks last through pages and sorting, not a change of what's listed.
  useEffect(() => {
    listing.current++;
    setPicked([]);
    setFound(undefined);
  }, [query.q, query.columnSearch, filters, conditions, scope, trashed, date]);

  // Until a column is clicked, the list is in the resource's own order.
  // Searched with an engine, the rows follow no column until one is chosen.
  const byRank = resource.ranked && query.q.trim() !== '';
  const order = query.sort ? readOrder(query.sort) : byRank ? [] : resource.sort;
  const sortable = (key: string) => resource.fields.some((f) => f.key === key && f.sortable);
  // Those with a heading to say so.
  const marked = order.filter((o) => columns.some((f) => f.sortable && f.key === o.key));

  const sortBy = (key: string, adding: boolean) => {
    // The server only takes sortable columns, so build on those.
    const next = clicked(order.filter((o) => sortable(o.key)), key, adding);
    setQuery((c) => ({ ...c, page: 1, sort: writeOrder(next) }));
  };

  /** Pick every row the search, filters and scope match, on all pages. */
  const pickAll = () => {
    const asked = params();
    asked.set('per_page', String(PAGE_SIZE));
    const from = listing.current;
    setGathering(true);
    everyRow((page, next) => {
      asked.set('page', String(page));
      if (next) asked.set('cursor', next);
      return request<Page>(`${related?.url ?? endpoint(resource)}?${asked}`);
    }, reach)
      // Unless what's listed changed meanwhile.
      .then((all) => {
        if (from !== listing.current) return;
        setFound(all.length);
        if (all.length <= reach) setPicked(all);
      })
      .catch(onError)
      .finally(() => setGathering(false));
  };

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

  const showScope = (key: string) => {
    if (key === scope) return;
    setData(undefined);
    setLoading(true);
    setScope(key);
    setQuery((c) => ({ ...c, page: 1 }));
  };

  const showTrash = (shown: boolean) => {
    if (split && !mayLeave()) return;
    setTrashed(shown);
    if (resource.default_scope) setScope(usualScope(shown));
    // Filters left alone follow along; ones the user set stay.
    if (changed(filters, shownOnly(waits, usualFilters(!shown))).length === 0) setFilters(usualFilters(shown));
    say('');
    setData(undefined);
    setQuery((c) => ({ ...c, page: 1 }));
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

  const toggle = (row: Row, event: ChangeEvent<HTMLInputElement>) => {
    const { checked } = event.target;
    const from = (event.nativeEvent as MouseEvent).shiftKey ? anchor.current : undefined;
    anchor.current = row.id;
    setPicked((chosen) => pick(chosen, span(rows, from, row.id), checked));
  };

  const refreshAfterAction = (message: NoticeContent) => {
    say(message);
    setVersion((v) => v + 1);
  };

  const done = (message: NoticeContent) => {
    setPicked([]);
    refreshAfterAction(message);
  };

  /** After one row is deleted or restored, the other picks stay. */
  const forget = (row: Row, message = '') => {
    say(message);
    setPicked((chosen) => pick(chosen, [row], false));
    setVersion((v) => v + 1);
  };

  const { dialog, ask } = useConfirm();
  const [attaching, setAttaching] = useState(false);
  const linkable = related?.attachable && resource.can.update && resource.fields.some((field) =>
    field.key === related.key && !field.readonly && field.on_form) ? related : undefined;
  const canAttach = Boolean(linkable && permitted('attach'));
  const canDetach = Boolean(linkable && permitted('detach'));
  const detach = (row: Row) => {
    if (!linkable || !canDetach) return;
    ask({
      label: t('related_panel.detach'),
      text: t('related_panel.confirm_detach', { id: row.id }),
      onYes: () => {
        request(`${linkable.url}/members/${segment(row.id)}`, 'DELETE')
          .then(() => forget(row, t('related_panel.detached')))
          .catch(onError);
      },
    });
  };

  const remove = (row: Row) => {
    const question = resource.trash ? 'list.confirm_trash' : 'list.confirm_delete';
    ask({
      label: t('actions.delete'),
      text: t(question, { id: row.id, name: titleOf(resource, row.id, row) }),
      details: deleteImpact(resource, [row.id]),
      danger: true,
      onYes: () => {
        const message = recordMessage(resource.name, resource.trash ? 'trashed' : 'deleted');
        // The message goes where Undo is, until the time to undo is up.
        if (resource.undo_seconds) {
          holdDelete(resource, [row.id], message, onError);
          return forget(row);
        }
        request(endpoint(resource, row.id), 'DELETE')
          .then(() => forget(row, message))
          .catch((error) => onError(recordFailure(resource.name, 'delete_failed', error)));
      },
    });
  };

  const [exporting, setExporting] = useState(false);
  const [importing, setImporting] = useState(false);

  const hasFilters = filterable.length > 0 || resource.filters.length > 0;
  const facetCounts = facetResult?.key === facetSearch(params()) ? facetResult.counts : undefined;
  const toolbar = searchable || hasFilters || showGroups;
  // What can be done with the picked rows lies over the search and filters.
  const covered = toolbar && selectable && selected.length > 0;
  // On a phone the bar is docked at the foot instead, and covers nothing up here.
  const wide = useWideList();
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
  const cards = grid || (!wide && resource.mobile_card != null && (layouts.length === 1 || mapView));
  const applied = appliedCount(filters) + conditions.length;
  const position = resource.position;
  const canReorder = position && !group && !related && !trashed && !mapView && !customView && !board && !calendar && !timeline &&
    !scope && !query.q && !Object.values(query.columnSearch).some(Boolean) &&
    !applied && !date && !query.sort && !hidden.size;
  const moveRow = async (from: Id, to: Id) => {
    if (!canReorder || !data || reordering || data.page !== query.page) return;
    setReordering(true);
    const size = Number(query.per_page);
    try {
      await request(`${endpoint(resource)}/reorder`, 'POST', {
        from, to, page: data.page, ids: rows.map(row => row.id),
        per_page: resource.page_sizes.includes(size) ? size : resource.per_page,
      });
      say(t('reorder.saved'));
    } catch (error) {
      if (error instanceof ApiError && error.status !== 401) {
        say(error.fields[position] ?? error.message);
      } else {
        onError(error);
      }
    } finally {
      setVersion(v => v + 1);
      setReordering(false);
    }
  };
  const docked = selected.length > 0 && (toolbar || cards);
  const barPosition = toolbar ? 'col-start-1 row-start-1 sm:z-10' : 'min-h-12';

  const emptyRows = (
    <div className="px-4 py-12 text-center text-slate-500">
      {resource.empty_state && !narrowed && !trashed ? (
        <>
          <p className="font-medium text-slate-700">{resource.empty_state.title}</p>
          {resource.empty_state.text && <p className="mt-1 text-sm">{resource.empty_state.text}</p>}
          <div className="mt-3" />
        </>
      ) : (
        <p className="mb-3">{t(narrowed ? 'list.no_match' : 'list.empty')}</p>
      )}
      {narrowed ? (
        <button type="button" className="btn" onClick={clearFilters}>{t('list.clear_filters')}</button>
      ) : (
        (related || !resource.index_controls) && create
      )}
    </div>
  );
  const displayRows = (
    <Rows
      {...{ resource, columns, cards, marked, bin, onError, showIdentifier }}
      resources={resources}
      grid={grid}
      reorder={canReorder ? { busy: reordering, move: moveRow } : undefined}
      scoped={scopedColumns !== undefined}
      trail={related?.trail}
      parent={parent}
      groupBy={tableGroup ? resource.fields.find((f) => f.key === tableGroup) : undefined}
      rows={data?.rows}
      summaries={hidden.size ? undefined : data?.summaries}
      onDistribution={hidden.size ? undefined : setDistribution}
      onSort={sortBy}
      selection={selectable ? {
        ids: selected,
        all: allSelected,
        toggle,
        togglePage: () => setPicked((chosen) => pick(chosen, rows, !allSelected)),
      } : undefined}
      onForget={forget}
      deletable={mayDestroy}
      onRemove={remove}
      columnSearch={columnDraft}
      onColumnSearch={(key, value) => setColumnDraft((current) => ({ ...current, [key]: value }))}
      onSaved={() => setVersion((v) => v + 1)}
      onActionDone={refreshAfterAction}
      rowAction={canDetach && linkable ? (row) => (row._can ?? resource.can).update
        && !row._held_by && !row._locked?.includes(linkable.key) && !row._hidden?.includes(linkable.key)
        && <button type="button" className="btn-icon w-auto px-2 pointer-coarse:w-auto"
          aria-label={t('related_panel.detach_record', { id: row.id })} onClick={() => detach(row)}>
          {t('related_panel.detach')}
        </button> : undefined}
      empty={emptyRows}
    />
  );

  return (
    <>
      {dialog}
      {creating && canAdd && related && parent && (
        <CreateRecordDialog resource={resource} resources={resources} parent={{ ...parent, label: related.parentLabel }}
          onError={onError} onCancel={() => setCreating(false)} onSave={() => {
            setCreating(false);
            refreshAfterAction(recordMessage(resource.name, 'created'));
          }} />
      )}
      {attaching && canAttach && linkable && <AttachDialog url={linkable.url} resource={resource.label}
        onClose={() => setAttaching(false)} onError={onError} onDone={() => {
          setAttaching(false);
          refreshAfterAction(t('related_panel.attached'));
        }} />}
      {importing && <ImportDialog resource={resource} onClose={() => setImporting(false)}
        onCreated={() => setVersion((value) => value + 1)} onError={onError} />}
      {exporting && <ExportDialog key={scope} resource={resource} scopedColumns={scopedColumns} shown={mayChoose ? columns.map((f) => f.key) : undefined} params={params()} selected={selected} onClose={() => setExporting(false)} onError={onError} />}
      {!related && <PageTitle text={resource.label} />}
      <Heading
        resource={resource}
        related={!!related}
        parent={parent}
        headingInPanel={headingInPanel}
        reload={headingInPanel ? () => setVersion((v) => v + 1) : undefined}
        loading={loading}
        trashed={trashed}
        create={create}
        onTrash={showTrash}
        onExport={() => setExporting(true)}
        onImport={() => setImporting(true)}
        relatedAction={canAttach && <button type="button" className="btn" onClick={() => setAttaching(true)}>
          {t('related_panel.attach')}
        </button>}
        viewsMenu={!related && resource.views ? <ViewsMenu resource={resource} onError={onError} /> : undefined}
        layoutMenu={layouts.length > 1 ? (
          <div role="group" className="inline-flex max-w-full overflow-x-auto rounded-md border border-slate-300 bg-white" aria-label={t('list.layout')}>
            {layouts.map(({ key, label }) => <button type="button" key={key}
              className={`cursor-pointer whitespace-nowrap px-3 py-1.5 text-sm pointer-coarse:py-2.5 not-first:border-s not-first:border-slate-300 focus-visible:relative ${layout === key ? 'bg-slate-200 font-medium text-slate-900' : 'text-slate-600 hover:bg-slate-50 hover:text-slate-900'}`} aria-pressed={layout === key}
              onClick={() => {
                if (layout === key || (split && !mayLeave())) return;
                if (timeline || (offerTimeline && key === 'timeline')) {
                  setData(undefined);
                  setLoading(true);
                  setQuery(current => ({ ...current, page: 1 }));
                  setPicked([]);
                }
                setLayout(key);
                if (key === 'kanban' || key === 'calendar' || key === 'tree' || (offerSplit && key === 'split')) setPicked([]);
              }}>{label}</button>)}
          </div>
        ) : undefined}
        columnsMenu={mayChoose && !grid && !board && !calendar && !split && !timeline && !treeView ? <ColumnsMenu resource={resource} columns={indexColumns} chosen={columnChoice} onChange={chooseColumns} /> : undefined}
        onDone={refreshAfterAction}
        onError={onError}
      />

      <Notice key={notice.revision} message={notice.message} />
      <UpdatesBar shown={outdated} nested={!!related} onRefresh={() => {
        setOutdated(false);
        setVersion((v) => v + 1);
        setCalendarRefreshes((v) => v + 1);
      }} />
      {!related && <Callouts all={resource.callouts} scope={resource.name} />}
      {!related && data && (
        <Slots
          resource={resource}
          place="index_before"
          subject={{ rows: data.rows, page: data.page, total: data.total, total_pages: data.total_pages, more: data.more }}
        />
      )}
      {refreshStatus !== 'blocked' && <ResourceCards cards={data?.cards} compact />}

      {Boolean(interval) && (
        <p role="status" className="mb-2 text-xs text-slate-500">
          {t(refreshStatus === 'on' ? 'list.auto_refresh' : 'list.refresh_failed')}
        </p>
      )}

      <div ref={table} hidden={refreshStatus === 'blocked'} className="card">
        <Scopes resource={resource} current={scope} counts={data?.scope_counts} onChange={showScope} />
        <div className="grid">
        {toolbar && (
          <div inert={covered && wide} className="col-start-1 row-start-1 flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-slate-200 px-3 py-2">
            {searchable && (
              <div className="relative min-w-0 flex-1 sm:w-full sm:max-w-xs sm:flex-none">
                <span className="pointer-events-none absolute inset-y-0 start-2.5 flex items-center text-slate-400">
                  <Icon name="search" />
                </span>
                <input
                  className="input ps-8"
                  type="search"
                  data-hotkey="search"
                  aria-label={t('list.search')}
                  placeholder={`${t('list.search')}…`}
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                />
              </div>
            )}
            {showGroups && (
              <label className="flex items-center gap-2 text-sm text-slate-600">
                {t('list.group_by')}
                <select
                  className="input w-auto"
                  value={group}
                  onChange={(e) => {
                    setGroup(e.target.value);
                    setQuery((c) => ({ ...c, page: 1 }));
                  }}
                >
                  <option value="">{t('list.no_group')}</option>
                  {groupable.map((key) => (
                    <option key={key} value={key}>{resource.fields.find((f) => f.key === key)?.label ?? key}</option>
                  ))}
                </select>
              </label>
            )}
            {hasFilters && (
              <>
                <button
                  type="button"
                  className="btn"
                  aria-expanded={unfolded}
                  aria-controls={filterPanelId}
                  onClick={() => setUnfolded((open) => !open)}
                >
                  <Icon name="filter" />
                  {t('list.filters')}
                  {applied > 0 && (
                    <span className="rounded-full bg-brand-button px-1.5 text-xs font-semibold text-on-dark">{applied}</span>
                  )}
                </button>
                <form
                  data-filters
                  id={filterPanelId}
                  className={unfolded ? 'flex w-full flex-wrap items-center gap-x-4 gap-y-2' : 'hidden'}
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (resource.defer_filters) applyFilters();
                  }}
                >
                  <Filters
                    resource={resource}
                    fields={filterable}
                    values={resource.defer_filters ? draft : filters}
                    counts={facetCounts}
                    onChange={filterBy}
                    onError={onError}
                  />
                  {resource.defer_filters && (
                    <button type="submit" className="btn-primary">{t('list.apply_filters')}</button>
                  )}
                  {resource.dynamic_filters && (
                    <DynamicFilters
                      resource={resource}
                      full={conditions.length >= MAX_CONDITIONS}
                      onAdd={addCondition}
                      onError={onError}
                    />
                  )}
                </form>
              </>
            )}
          </div>
        )}
        {/* Over the toolbar, or else always there: picking a row doesn't move the table. */}
        {selectable && (!cards || docked) && (
          <div className={`${barPosition} ${docked ? PHONE_DOCK : toolbar ? 'max-sm:hidden sm:invisible' : ''} flex flex-wrap content-center items-center gap-2 border-b border-slate-200 px-3 py-2 text-sm ${selected.length > 0 ? 'bg-brand-50' : 'bg-white'}`}>
            <span className="text-slate-500">{t('list.selected', { count: selected.length })}</span>
            {offerAll &&
              (matching !== undefined && matching > reach ? (
                <span className="text-slate-500">
                  {data.total === null
                    ? t('list.too_many_matching', { max: reach })
                    : t('list.too_many_to_select', { count: matching, max: reach })}
                </span>
              ) : (
                <button type="button" className="cursor-pointer font-medium text-brand-600 hover:underline" disabled={gathering} onClick={pickAll}>
                  {matching === undefined ? t('list.select_all_uncounted') : t('list.select_all_matching', { count: matching })}
                </button>
              ))}
            {selected.length > 0 && (
              <button type="button" className="cursor-pointer text-brand-600 hover:underline" onClick={() => setPicked([])}>
                {t('list.clear_selection')}
              </button>
            )}
            {tooMany && <span className="text-red-700">{t('list.too_many_selected', { max: reach })}</span>}
            <fieldset disabled={tooMany} className="contents">
              {trashed ? (
                <TrashButtons resource={resource} ids={selected} name={picked.length === 1 ? titleOf(resource, picked[0].id, picked[0]) : undefined} can={bin} onDone={(_, message) => done(message ?? '')} onError={onError} />
              ) : (
                <>
                  {bulk && !many && <BulkEdit resource={resource} ids={selected} onDone={done} onError={onError} />}
                  <Actions resource={resource} parent={parent} ids={selected} view="index" confirm={unseen} only={many ? resource.actions.filter((a) => a.background).map((a) => a.key) : runnable} rows={judged} onDone={done} onError={onError} />
                  {canDelete && !many && (
                    <BulkDelete resource={resource} ids={selected} row={picked.length === 1 ? picked[0] : undefined} onDone={done} onError={onError} />
                  )}
                </>
              )}
            </fieldset>
          </div>
        )}
        </div>
        {resource.date_hierarchy && !related && (
          <DateHierarchy resource={resource} date={date} others={apartFromDate()} version={version} onPick={showDate} onError={onError} />
        )}
        <FilterChips
          resource={resource}
          fields={filterable}
          values={filters}
          conditions={conditions.flatMap((condition, index) => {
            const field = resource.fields.find((item) => item.key === condition.field);
            if (!field) return [];
            return [{ index, label: field.label, text: conditionPhrase(field, condition, t) }];
          })}
          onRemove={removeFilters}
          onRemoveCondition={removeCondition}
          onClear={clearAppliedFilters}
          onError={onError}
        />
        {mapView && data && (
          <Suspense fallback={<p role="status" className="p-3">{t('app.loading')}</p>}>
            <ListMap resource={resource} rows={data.rows} />
          </Suspense>
        )}
        {!board && !calendar && !timeline && !treeView && noColumns && <p role="status" className="px-3 py-2 text-sm text-slate-600">{t('list.no_scope_columns')}</p>}
        {tree && !treeView && <p role="status" className="border-b border-slate-200 px-3 py-2 text-sm text-slate-600">{t('tree.flat')}</p>}
        {treeView ? (
          <Suspense fallback={<ListSkeleton cards={false} columns={2} />}>
            <TreeView resource={resource} scope={scope} version={version + calendarRefreshes} hidden={hidden} onMoved={refreshAfterAction} onError={onError} />
          </Suspense>
        ) : loading && !data && !calendar ? <ListSkeleton cards={cards || board} columns={columns.length} /> : calendar ? (
          <Suspense fallback={<ListSkeleton cards />}>
            <ListCalendar resource={resource} filters={params().toString()} hidden={hidden}
              version={version + calendarRefreshes} onError={onError} />
          </Suspense>
        ) : board ? (
          data && <Kanban resource={resource} rows={rows} onSaved={refreshAfterAction} onError={onError} />
        ) : split ? (
          <SplitList {...{ resource, resources, rows, onError }} onChanged={refreshAfterAction}
            empty={t(narrowed ? 'list.no_match' : 'list.empty')} />
        ) : timeline ? (
          <ListTimeline {...{ resource, rows }} empty={emptyRows} />
        ) : customView && data ? (
          <CustomListView key={customView.key} kind={customView.key} resource={resource.name} data={data}>
            {displayRows}
          </CustomListView>
        ) : displayRows}
        {data && !calendar && !treeView && (
          <Pager
            resource={resource}
            infinite={infinite}
            data={data}
            loadingMore={loading || data.page !== query.page}
            perPage={query.per_page}
            onPerPage={(size) => setQuery((c) => ({ ...c, page: 1, per_page: size }))}
            onPage={(page) => setQuery((c) => ({ ...c, page }))}
            onCursor={goTo}
          />
        )}
      </div>
      {!related && data && (
        <Slots
          resource={resource}
          place="index_after"
          subject={{ rows: data.rows, page: data.page, total: data.total, total_pages: data.total_pages, more: data.more }}
        />
      )}
      {chartField && chartUrl && <Distribution key={chartUrl} field={chartField} url={chartUrl} onClose={() => setDistribution(undefined)} />}
      {docked && <div className="h-32 sm:hidden" />}
    </>
  );
}
