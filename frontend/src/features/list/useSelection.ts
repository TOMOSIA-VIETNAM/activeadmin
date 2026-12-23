import { type ChangeEvent, type Dispatch, type SetStateAction, useEffect, useRef, useState } from 'react';
import { endpoint, type List as Page, request, type Resource, type Row, type Id } from '../../api/api';
import { everyRow, MAX_PICKED, MAX_PICKED_IN_BACKGROUND, PAGE_SIZE, pick, span } from './selection';
import type { Related, useListQuery } from './useListQuery';

type Options = {
  resource: Resource;
  related: Related | undefined;
  listQuery: ReturnType<typeof useListQuery>;
  data: Page | undefined;
  rows: Row[];
  /** The chosen rows and whether more are being fetched: the list holds them, as loading reads them too. */
  picked: Row[];
  setPicked: Dispatch<SetStateAction<Row[]>>;
  setGathering: (gathering: boolean) => void;
  onError: (e: unknown) => void;
};

/** The chosen rows: picking them one by one, by range or all that match, and dropping them when the list changes. */
export function useSelection({ resource, related, listQuery, data, rows, picked, setPicked, setGathering, onError }: Options) {
  const { query, trashed, date, filters, conditions, scope, params } = listQuery;
  /** The row clicked last, where a Shift+click starts from. */
  const anchor = useRef<Id>(undefined);
  const selected = picked.map((r) => r.id);
  // How many matching rows were found when last gathering them all.
  const [found, setFound] = useState<number>();
  // Goes up when the list changes what it lists, which drops the picks.
  const listing = useRef(0);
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

  // Picks last through pages and sorting, not a change of what's listed.
  useEffect(() => {
    listing.current++;
    setPicked([]);
    setFound(undefined);
  }, [query.q, query.columnSearch, filters, conditions, scope, trashed, date]);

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

  const toggle = (row: Row, event: ChangeEvent<HTMLInputElement>) => {
    const { checked } = event.target;
    const from = (event.nativeEvent as MouseEvent).shiftKey ? anchor.current : undefined;
    anchor.current = row.id;
    setPicked((chosen) => pick(chosen, span(rows, from, row.id), checked));
  };

  return {
    selected, judged, runnable, allSelected, reach, tooMany, many, matching, offerAll, unseen, toggle, pickAll,
  };
}
