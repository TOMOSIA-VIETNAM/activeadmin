import { type Dispatch, type RefObject, type SetStateAction, useEffect, useEffectEvent, useMemo, useRef, useState } from 'react';
import { ApiError, endpoint, type List as Page, request, type Resource, type Row, type Field } from '../../api/api';
import { type Grown, heldPages, joinPages } from './infinite';
import { loadPages, START } from './cursor';
import { withoutHeld } from './held';
import { hiddenIds, useHeld, useSettled } from '../../lib/undo';
import { remember } from './browse';
import { facetSearch, type FacetCounts } from './facets';
import { useListScroll } from './useListScroll';
import { useJobsSettled } from '../../lib/jobs';
import { useRealtime } from '../realtime/useRealtime';
import { refresh } from './selection';
import type { Related, useListQuery } from './useListQuery';

/**
 * The rows the list holds, and what says they should be loaded again: a job or held delete that finished,
 * or someone else's change. `useListLoad` fills it.
 */
export function useListState(resource: Resource, related: Related | undefined, listQuery: ReturnType<typeof useListQuery>) {
  const { infinite } = listQuery;
  const [loaded, setData] = useState<Page>();
  // Rows deleted but still to be taken back aren't shown, nor counted.
  const held = useHeld();
  const hidden = useMemo(() => hiddenIds(held, resource.name), [held, resource.name]);
  const data = useMemo(() => withoutHeld(loaded, hidden), [loaded, hidden]);
  const [loading, setLoading] = useState(true);
  useListScroll(!related && infinite, !!data && !loading);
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

  return {
    data, setData, loading, setLoading, hidden, version, setVersion, calendarRefreshes, setCalendarRefreshes,
    rows, outdated, setOutdated, heard, asOf,
  };
}

type Load = {
  resource: Resource;
  related: Related | undefined;
  listQuery: ReturnType<typeof useListQuery>;
  listed: ReturnType<typeof useListState>;
  /** The columns shown, for the summaries under them. */
  columns: Field[];
  /** The list on the page, which a refresh must not disturb. */
  table: RefObject<HTMLDivElement | null>;
  gathering: boolean;
  setPicked: Dispatch<SetStateAction<Row[]>>;
  onError: (e: unknown) => void;
};

/** Load what is asked for, and keep it fresh where the resource says how often. */
export function useListLoad({ resource, related, listQuery, listed, columns, table, gathering, setPicked, onError }: Load) {
  const {
    tableGroup, query, setQuery, setPlace, trashed, timeline, infinite, date, filters, conditions, scope,
    filterable, params, cursor, address,
  } = listQuery;
  const {
    data, setData, setLoading, version, setCalendarRefreshes, setOutdated, heard, asOf,
  } = listed;
  // With infinite scroll, the pages loaded so far, so a new one is all that's fetched.
  const grown = useRef<Grown | undefined>(undefined);
  const [facetResult, setFacetResult] = useState<{ key: string; counts: FacetCounts }>();
  const interval = resource.refresh_every_ms;
  // The query whose load failed, so a further page can be asked for again.
  const [failedQuery, setFailedQuery] = useState<unknown>();
  // A total is only sent when asked for, so showing its column loads again.
  const summed = columns.some((field) => field.summaries?.length);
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

  useEffect(() => {
    let stale = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let displayedPage = data?.page;
    const asked = params();
    const facetKey = facetSearch(asked);
    const hasFacets = filterable.some((field) => field.facets);
    const base = related?.url ?? endpoint(resource);
    if (!related) asked.set('cards', '1');
    if (summed) asked.set('summaries', '1');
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
          setFailedQuery(query);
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
  }, [query, filters, conditions, scope, trashed, date, version, interval, related?.url, tableGroup, timeline, infinite, cursor, summed]);

  return { facetResult, refreshStatus, interval, stalled: failedQuery === query };
}
