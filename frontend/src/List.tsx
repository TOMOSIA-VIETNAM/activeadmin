import { type ChangeEvent, useEffect, useRef, useState } from 'react';
import useConfirm from './components/useConfirm';
import Actions, { actionsOn } from './Actions';
import Icon from './components/Icon';
import Tip from './components/Tip';
import BulkDelete from './BulkDelete';
import BulkEdit from './BulkEdit';
import { remember } from './browse';
import { download, endpoint, type Field, type List as Page, request, type Resource, type Row, type Id, shortId } from './api';
import Filters from './Filters';
import InlineCell from './InlineCell';
import { Value } from './fields';
import { t } from './i18n';
import { readList, writeList } from './listUrl';
import Notice from './Notice';
import Scopes from './Scopes';
import TrashButtons from './TrashButtons';
import { href } from './route';
import { clicked, readOrder, writeOrder } from './sort';
import { changed, type Values } from './filtering';
import { everyRow, MAX_PICKED, PAGE_SIZE, pick, refresh, span } from './selection';

type Props = {
  resource: Resource;
  onError: (e: unknown) => void;
  /** Set when listing the rows that point at a record, on that record's page. */
  related?: { url: string; key: string; from: string; id: string };
};

/** Where the bar for picked rows goes on a narrow screen. */
const PHONE_DOCK = 'max-sm:fixed max-sm:inset-x-0 max-sm:bottom-0 max-sm:z-20 max-sm:border-t max-sm:shadow-lg';

export default function List({ resource, onError, related }: Props) {
  const [data, setData] = useState<Page>();
  // A list inside a record's page leaves the address to the record.
  const [start] = useState(() => (related ? new URLSearchParams() : readList()));
  const [search, setSearch] = useState(start.get('q') ?? '');
  const [query, setQuery] = useState({
    q: start.get('q') ?? '',
    page: Number(start.get('page')) || 1,
    sort: writeOrder(readOrder(start.get('sort') ?? '', start.get('dir') ?? '')),
    per_page: start.get('per_page') ?? String(resource.per_page),
  });
  const [trashed, setTrashed] = useState(resource.trash && start.get('trashed') === '1');
  // What the filters are set to before being touched; the trash shows everything.
  const usualFilters = (inTrash: boolean): Values => {
    if (inTrash) return {};
    const fields = resource.fields
      .filter((f) => f.filterable && f.key !== related?.key)
      .map((f) => [f.key, f.filter_default] as const);
    const own = resource.filters.map((f) => [f.key, f.default] as const);
    return Object.fromEntries([...fields, ...own].filter((one): one is [string, string] => one[1] !== null));
  };
  const [filters, setFilters] = useState<Values>(() => ({
    // A link from a count asks for no defaults, to show what was counted.
    ...(start.get('defaults') === '0' ? {} : usualFilters(trashed)),
    ...Object.fromEntries(
      [...start].filter(([key]) => key.startsWith('f.')).map(([key, value]) => [key.slice(2), value]),
    ),
  }));
  // The tab a list opens on; the trash shows everything.
  const usualScope = (inTrash: boolean) => (inTrash ? '' : (resource.default_scope ?? ''));
  const [scope, setScope] = useState(() => {
    const asked = start.get('scope');
    // With no "All" tab, asking for everything gets the usual one.
    return asked === null || (asked === '' && resource.without_all) ? usualScope(trashed) : asked;
  });
  const [version, setVersion] = useState(0);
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
  const [notice, setNotice] = useState('');
  // Whether a narrow screen is showing the filters.
  const [unfolded, setUnfolded] = useState(false);

  // The foreign key would repeat the same record on every row.
  const columns = resource.fields.filter((f) => f.on_index && f.key !== related?.key);
  const searchable = resource.fields.some((f) => f.searchable);
  const filterable = resource.fields.filter((f) => f.filterable && f.key !== related?.key);
  const narrowed = scope !== usualScope(trashed) || query.q !== '' || Object.values(filters).some(Boolean);
  const base = href(resource.name);
  // A new related record needs the form to take the foreign key.
  const canAdd =
    !trashed &&
    resource.can.create &&
    (!related || resource.fields.some((f) => f.key === related.key && f.on_form && !f.readonly));
  const newPage = related
    ? `${base}/new?${new URLSearchParams({ [related.key]: related.id, from: related.from })}`
    : `${base}/new`;
  // What can be done with what's in the trash.
  const bin = { restore: resource.can.update, delete: resource.can.delete };
  const bulk = resource.bulk.length > 0;
  const selectable = trashed ? bin.restore || bin.delete : bulk || resource.can.delete || actionsOn(resource, 'index').length > 0;
  const rows = data?.rows ?? [];
  // Actions that would run on at least one of the selected rows, if rows differ.
  const judged = picked.filter((r) => r._can);
  const runnable = judged.length > 0 ? judged.flatMap((r) => r._can!.actions) : undefined;
  const allSelected = rows.length > 0 && rows.every((r) => selected.includes(r.id));
  // The trash is worked through one record at a time, so it has no limit.
  const tooMany = !trashed && picked.length > MAX_PICKED;
  // With the whole page picked, the rest may be wanted too.
  // Uncounted lists only say how many match once they've all been asked for.
  const matching = data?.total ?? found;
  const offerAll =
    allSelected && !!data && (data.page > 1 || data.more) && (matching === undefined || picked.length < matching);
  // Some of what's picked is out of sight.
  const unseen = picked.some((p) => !rows.some((r) => r.id === p.id));

  const editableCell = (f: Field, row: Row) =>
    f.inline_editable &&
    !f.readonly &&
    // No target: the user may not see what there is to choose from.
    (f.kind !== 'belongs_to' || f.target !== null) &&
    !row._trashed &&
    !row._locked?.includes(f.key) &&
    !row._hidden?.includes(f.key) &&
    (row._can ?? resource.can).update;

  // Wait for a pause in typing before searching.
  useEffect(() => {
    const timer = setTimeout(
      () => setQuery((c) => (c.q === search ? c : { ...c, q: search, page: 1 })),
      300,
    );
    return () => clearTimeout(timer);
  }, [search]);

  /** What the list is showing, as the API's query parameters. */
  const params = () => {
    const all = new URLSearchParams({ ...query, page: String(query.page) });
    for (const [key, value] of Object.entries(filters)) {
      if (!value) continue;
      const [column, end] = key.split('.');
      const time = resource.fields.some((f) => f.key === column && f.kind === 'datetime');
      // The days picked are the user's own, so send when they start and end.
      const sent = time && end
        ? new Date(`${value}T${end === 'to' ? '23:59:59.999' : '00:00:00'}`).toISOString()
        : value;
      all.set(`f.${key}`, sent);
    }
    if (scope) all.set('scope', scope);
    if (trashed) all.set('trashed', '1');
    return all;
  };

  /** The same, as the address writes it. */
  const address = () => {
    // Only what differs from how the list starts, to keep the address short.
    const kept = new URLSearchParams();
    if (query.q) kept.set('q', query.q);
    if (query.sort) kept.set('sort', query.sort);
    if (query.page > 1) kept.set('page', String(query.page));
    if (query.per_page !== String(resource.per_page)) kept.set('per_page', query.per_page);
    if (scope !== usualScope(trashed)) kept.set('scope', scope);
    if (trashed) kept.set('trashed', '1');
    for (const [key, value] of changed(filters, usualFilters(trashed))) kept.set(`f.${key}`, value);
    return kept;
  };

  useEffect(() => {
    if (!related) writeList(resource.name, address());
  }, [query, filters, scope, trashed]);

  useEffect(() => {
    // A slower, older response must not overwrite a newer one.
    let stale = false;
    const asked = params();
    const shown = address().toString();
    request<Page>(`${related?.url ?? endpoint(resource)}?${asked}`)
      .then((next) => {
        if (stale) return;
        if (next.rows.length === 0 && next.page > 1) {
          // Uncounted, the last page is unknown: step back if this one emptied.
          const back = next.total_pages ?? (data?.page === next.page ? next.page - 1 : 1);
          setQuery((c) => ({ ...c, page: back }));
        } else {
          setData(next);
          setPicked((chosen) => refresh(chosen, next.rows));
          // For going through these from a record's page.
          if (!related) {
            asked.delete('page');
            remember(resource.name, {
              query: asked.toString(),
              address: shown,
              page: next.page,
              perPage: Number(query.per_page),
              total: next.total,
              more: next.more,
              ids: next.rows.map((r) => r.id),
            });
          }
        }
      })
      .catch(onError);
    return () => {
      stale = true;
    };
  }, [query, filters, scope, trashed, version]);

  // Picks last through pages and sorting, not a change of what's listed.
  useEffect(() => {
    listing.current++;
    setPicked([]);
    setFound(undefined);
  }, [query.q, filters, scope, trashed]);

  // Until a column is clicked, the list is in the resource's own order.
  const order = query.sort ? readOrder(query.sort) : resource.sort;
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
    everyRow((page) => {
      asked.set('page', String(page));
      return request<Page>(`${related?.url ?? endpoint(resource)}?${asked}`);
    })
      // Unless what's listed changed meanwhile.
      .then((all) => {
        if (from !== listing.current) return;
        setFound(all.length);
        if (all.length <= MAX_PICKED) setPicked(all);
      })
      .catch(onError)
      .finally(() => setGathering(false));
  };

  const filterBy = (key: string, value: string) => {
    setFilters((c) => ({ ...c, [key]: value }));
    setQuery((c) => ({ ...c, page: 1 }));
  };

  const showScope = (key: string) => {
    setScope(key);
    setQuery((c) => ({ ...c, page: 1 }));
  };

  const showTrash = (shown: boolean) => {
    setTrashed(shown);
    if (resource.default_scope) setScope(usualScope(shown));
    // Filters left alone follow along; ones the user set stay.
    if (changed(filters, usualFilters(!shown)).length === 0) setFilters(usualFilters(shown));
    setNotice('');
    setData(undefined);
    setQuery((c) => ({ ...c, page: 1 }));
  };

  const clearFilters = () => {
    setSearch('');
    setFilters({});
    setScope(usualScope(trashed));
    setQuery((c) => ({ ...c, q: '', page: 1 }));
  };

  const toggle = (row: Row, event: ChangeEvent<HTMLInputElement>) => {
    const { checked } = event.target;
    const from = (event.nativeEvent as MouseEvent).shiftKey ? anchor.current : undefined;
    anchor.current = row.id;
    setPicked((chosen) => pick(chosen, span(rows, from, row.id), checked));
  };

  const done = (message: string) => {
    setNotice(message);
    setPicked([]);
    setVersion((v) => v + 1);
  };

  /** After one row is deleted or restored, the other picks stay. */
  const forget = (row: Row) => {
    setNotice('');
    setPicked((chosen) => pick(chosen, [row], false));
    setVersion((v) => v + 1);
  };

  const { dialog, ask } = useConfirm();

  const remove = (row: Row) => {
    const question = resource.trash ? 'list.confirm_trash' : 'list.confirm_delete';
    ask({
      label: t('actions.delete'),
      text: t(question, { id: row.id }),
      danger: true,
      onYes: () =>
        request(endpoint(resource, row.id), 'DELETE')
          .then(() => forget(row))
          .catch(onError),
    });
  };

  const exportCsv = () => {
    download(`${endpoint(resource)}/export?${params()}`, `${resource.name}.csv`).catch(onError);
  };

  const toolbar = searchable || filterable.length > 0 || resource.filters.length > 0;
  // What can be done with the picked rows lies over the search and filters.
  const covered = toolbar && selectable && selected.length > 0;
  const hasFilters = filterable.length > 0 || resource.filters.length > 0;
  // On a phone the bar is docked at the foot instead, and covers nothing up here.
  const overlaid = window.matchMedia('(min-width: 40rem)').matches;
  // A date's two ends count once.
  const applied = new Set(Object.keys(filters).filter((k) => filters[k]).map((k) => k.split('.')[0])).size;

  return (
    <>
      {dialog}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        {related ? (
          <h2 className="text-lg font-semibold">{resource.label}</h2>
        ) : (
          <h1 className="text-xl font-bold tracking-tight text-slate-900">{resource.label}</h1>
        )}
        <div className="flex flex-wrap gap-2">
          {!related && resource.trash && (
            <button
              type="button"
              className={trashed ? 'btn bg-slate-200' : 'btn'}
              aria-pressed={trashed}
              onClick={() => showTrash(!trashed)}
            >
              <Icon name="trash" />
              {t('list.trash')}
            </button>
          )}
          {!related && resource.exportable && (
            <button type="button" className="btn" onClick={exportCsv}>
              <Icon name="download" />
              {t('actions.export')}
            </button>
          )}
          {!related && !trashed && (
            <Actions
              resource={resource}
              standalone
              view="index"
              // What's picked stays: the action didn't run on it.
              onDone={(message) => {
                setNotice(message);
                setVersion((v) => v + 1);
              }}
              onError={onError}
            />
          )}
          {canAdd && (
            <a href={newPage} className="btn-primary">
              <Icon name="plus" />
              {t('actions.new')}
            </a>
          )}
        </div>
      </div>

      <Notice message={notice} />

      <div className="card">
        <Scopes resource={resource} current={scope} counts={data?.scope_counts} onChange={showScope} />
        <div className="grid">
        {toolbar && (
          <div inert={covered && overlaid} className="col-start-1 row-start-1 flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-slate-200 px-3 py-2">
            {searchable && (
              <div className="relative min-w-0 flex-1 sm:w-full sm:max-w-xs sm:flex-none">
                <span className="pointer-events-none absolute inset-y-0 left-2.5 flex items-center text-slate-400">
                  <Icon name="search" />
                </span>
                <input
                  className="input pl-8"
                  type="search"
                  aria-label={t('list.search')}
                  placeholder={`${t('list.search')}…`}
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                />
              </div>
            )}
            {/* A phone folds the filters away; they'd push the rows off the screen. */}
            {hasFilters && (
              <button
                type="button"
                className="btn sm:hidden"
                aria-expanded={unfolded}
                onClick={() => setUnfolded((open) => !open)}
              >
                <Icon name="filter" />
                {t('list.filters')}
                {applied > 0 && (
                  <span className="rounded-full bg-brand-600 px-1.5 text-xs font-semibold text-white">{applied}</span>
                )}
              </button>
            )}
            <div className={`${unfolded ? 'flex' : 'hidden'} w-full flex-wrap items-center gap-x-4 gap-y-2 sm:contents`}>
              <Filters resource={resource} fields={filterable} values={filters} onChange={filterBy} onError={onError} />
            </div>
          </div>
        )}
        {/* Over the toolbar, or else always there: picking a row doesn't move the table. */}
        {selectable && (
          <div className={`${toolbar ? `col-start-1 row-start-1 sm:z-10 ${covered ? PHONE_DOCK : 'max-sm:hidden sm:invisible'}` : 'min-h-12'} flex flex-wrap content-center items-center gap-2 border-b border-slate-200 px-3 py-2 text-sm ${selected.length > 0 ? 'bg-brand-50' : 'bg-white'}`}>
            <span className="text-slate-500">{t('list.selected', { count: selected.length })}</span>
            {offerAll &&
              (matching !== undefined && matching > MAX_PICKED ? (
                <span className="text-slate-500">
                  {data.total === null
                    ? t('list.too_many_matching', { max: MAX_PICKED })
                    : t('list.too_many_to_select', { count: matching, max: MAX_PICKED })}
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
            {tooMany && <span className="text-red-700">{t('list.too_many_selected', { max: MAX_PICKED })}</span>}
            <fieldset disabled={tooMany} className="contents">
              {trashed ? (
                <TrashButtons resource={resource} ids={selected} can={bin} onDone={() => done('')} onError={onError} />
              ) : (
                <>
                  {bulk && <BulkEdit resource={resource} ids={selected} onDone={done} onError={onError} />}
                  <Actions resource={resource} ids={selected} view="index" confirm={unseen} only={runnable} rows={judged} onDone={done} onError={onError} />
                  {resource.can.delete && (
                    <BulkDelete resource={resource} ids={selected} onDone={done} onError={onError} />
                  )}
                </>
              )}
            </fieldset>
          </div>
        )}
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-slate-200 bg-slate-50 text-xs text-slate-500">
              <tr>
                {selectable && (
                  <th className="w-10 px-3 py-2">
                    <input
                      type="checkbox"
                      className="checkbox"
                      aria-label={t('list.select_all')}
                      checked={allSelected}
                      onChange={() => setPicked((chosen) => pick(chosen, rows, !allSelected))}
                    />
                  </th>
                )}
                <th className="px-3 py-2 font-medium">ID</th>
                {columns.map((f) => {
                  const at = marked.findIndex((o) => o.key === f.key);
                  const by = marked[at];
                  return (
                    <th
                      key={f.key}
                      className={`whitespace-nowrap px-3 py-2 font-medium ${(['number', 'money', 'aggregate'].includes(f.kind) && f.full === undefined) ? 'text-right' : ''}`}
                      aria-sort={by ? (by.descending ? 'descending' : 'ascending') : undefined}
                    >
                      {f.sortable ? (
                        <button
                          type="button"
                          className="cursor-pointer select-none hover:text-slate-900"
                          title={t('list.sort_hint')}
                          onClick={(e) => sortBy(f.key, e.shiftKey)}
                        >
                          {f.label} {by ? (by.descending ? '↓' : '↑') : '↕'}
                          {by && marked.length > 1 && <sup className="ml-0.5 text-brand-600">{at + 1}</sup>}
                        </button>
                      ) : (
                        f.label
                      )}
                    </th>
                  );
                })}
                <th className="sticky right-0 bg-slate-50 px-3 py-2"><span className="sr-only">{t('list.actions')}</span></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {data?.rows.map((row) => (
                <tr key={row.id} className="group/row hover:bg-slate-50">
                  {selectable && (
                    <td className="px-3 py-1.5">
                      <input
                        type="checkbox"
                        className="checkbox"
                        aria-label={t('list.select_row', { id: row.id })}
                        checked={selected.includes(row.id)}
                        // Shift+click would otherwise also select the page's text.
                        onMouseDown={(e) => e.shiftKey && e.preventDefault()}
                        onChange={(e) => toggle(row, e)}
                      />
                    </td>
                  )}
                  <td className="px-3 py-1.5">
                    <a href={`${base}/${row.id}`} className="font-medium text-brand-600 hover:underline" title={String(row.id)}>#{shortId(row.id)}</a>
                  </td>
                  {columns.map((f) =>
                    editableCell(f, row) ? (
                      <InlineCell
                        key={f.key}
                        resource={resource}
                        field={f}
                        row={row}
                        onSaved={() => setVersion((v) => v + 1)}
                        onError={onError}
                      />
                    ) : row._hidden?.includes(f.key) ? (
                      <td key={f.key} />
                    ) : (
                      <td
                        key={f.key}
                        className={`max-w-xs truncate px-3 py-1.5 ${(['number', 'money', 'aggregate'].includes(f.kind) && f.full === undefined) ? 'text-right' : ''} ${['datetime', 'date', 'time'].includes(f.kind) ? 'whitespace-nowrap' : ''}`}
                      >
                        {f === columns[0] && f.kind === 'text' && !f.component ? (
                          <a href={`${base}/${row.id}`} className="font-medium text-slate-900 hover:text-brand-600 hover:underline">
                            <Value field={f} row={row} recordUrl={endpoint(resource, row.id)} />
                          </a>
                        ) : (
                          <Value field={f} row={row} recordUrl={endpoint(resource, row.id)} />
                        )}
                      </td>
                    ),
                  )}
                  <td className="sticky right-0 whitespace-nowrap bg-white px-3 py-1 text-right group-hover/row:bg-slate-50">
                    {row._trashed ? (
                      <span className="inline-flex items-center">
                        <Tip text={t('actions.view')}>
                          <a href={`${base}/${row.id}`} className="btn-icon" aria-label={`${t('actions.view')} #${shortId(row.id)}`}>
                            <Icon name="eye" />
                          </a>
                        </Tip>
                        <TrashButtons
                          icons
                          resource={resource}
                          ids={[row.id]}
                          can={row._can ?? bin}
                          onDone={() => forget(row)}
                          onError={onError}
                        />
                      </span>
                    ) : (
                      <span className="inline-flex items-center">
                        {/* A phone has room for two; the ID and the name open the record. */}
                        <Tip text={t('actions.view')} className="inline-flex max-sm:hidden">
                          <a href={`${base}/${row.id}`} className="btn-icon" aria-label={`${t('actions.view')} #${shortId(row.id)}`}>
                            <Icon name="eye" />
                          </a>
                        </Tip>
                        {(row._can ?? resource.can).update && (
                          <Tip text={t('actions.edit')}>
                            <a href={`${base}/${row.id}/edit`} className="btn-icon" aria-label={`${t('actions.edit')} #${shortId(row.id)}`}>
                              <Icon name="edit" />
                            </a>
                          </Tip>
                        )}
                        {resource.duplicate && (
                          <Tip text={t('actions.duplicate')} className="inline-flex max-sm:hidden">
                            <a href={`${base}/new?copy=${row.id}`} className="btn-icon" aria-label={`${t('actions.duplicate')} #${shortId(row.id)}`}>
                              <Icon name="copy" />
                            </a>
                          </Tip>
                        )}
                        {(row._can ?? resource.can).delete && (
                          <Tip text={t('actions.delete')}>
                            <button
                              type="button"
                              className="btn-icon text-red-600 hover:bg-red-50 hover:text-red-700"
                              aria-label={`${t('actions.delete')} #${shortId(row.id)}`}
                              onClick={() => remove(row)}
                            >
                              <Icon name="trash" />
                            </button>
                          </Tip>
                        )}
                      </span>
                    )}
                  </td>
                </tr>
              ))}
              {data?.rows.length === 0 && (
                <tr>
                  <td colSpan={columns.length + (selectable ? 3 : 2)} className="px-4 py-12 text-center text-slate-500">
                    <p className="mb-3">{t(narrowed ? 'list.no_match' : 'list.empty')}</p>
                    {narrowed ? (
                      <button type="button" className="btn" onClick={clearFilters}>{t('list.clear_filters')}</button>
                    ) : (
                      canAdd && <a href={newPage} className="btn-primary">{t('actions.new')}</a>
                    )}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        {data && (
          <div className="flex items-center justify-between border-t border-slate-200 px-3 py-2 text-sm text-slate-500">
            <div className="flex items-center gap-3">
              {data.total !== null && <span>{t('list.count', { count: data.total })}</span>}
              {(data.total !== null ? data.total > resource.page_sizes[0] : data.page > 1 || data.more || data.rows.length > resource.page_sizes[0]) && (
                <select
                  className="input w-auto"
                  aria-label={t('list.page_size')}
                  value={query.per_page}
                  onChange={(e) => setQuery((c) => ({ ...c, page: 1, per_page: e.target.value }))}
                >
                  {resource.page_sizes.map((size) => (
                    <option key={size} value={size}>{t('list.per_page', { count: size })}</option>
                  ))}
                </select>
              )}
            </div>
            <div className="flex items-center gap-2">
              <button type="button" className="btn" disabled={data.page <= 1} onClick={() => setQuery((c) => ({ ...c, page: c.page - 1 }))}>{t('actions.previous')}</button>
              {data.total_pages === null
                ? t('list.page_only', { page: data.page })
                : t('list.page', { page: data.page, total: data.total_pages })}
              <button type="button" className="btn" disabled={!data.more} onClick={() => setQuery((c) => ({ ...c, page: c.page + 1 }))}>{t('actions.next')}</button>
            </div>
          </div>
        )}
      </div>
      {covered && <div className="h-32 sm:hidden" />}
    </>
  );
}
