import Kanban from './Kanban';
import KeyHint from '../../components/KeyHint';
import { lazy, Suspense, useId, useRef, useState } from 'react';
import PageTitle from '../../components/PageTitle';
import useConfirm from '../../components/useConfirm';
import { actionsOn } from '../actions/Actions';
import FilterChips from './FilterChips';
import Heading from './Heading';
import Pager from './Pager';
import Rows from './Rows';
import ListSkeleton from './ListSkeleton';
import CustomListView from './CustomListView';
import { cardColumns, useWideList } from './layout';
import Icon from '../../components/Icon';
import ExportDialog from './ExportDialog';
import ImportDialog from './ImportDialog';
import Distribution from './Distribution';
import { holdDelete } from './holdDelete';
import { deleteImpact } from './deleteImpact';
import AttachDialog from './AttachDialog';
import { type NoticeContent, ApiError, endpoint, type AssociationAccess, request, type Resource, type Row, type Id, titleOf } from '../../api/api';
import Callouts from '../../components/Callouts';
import { conditionPhrase } from './dynamic';
import { facetSearch } from './facets';
import { recordMessage, t } from '../../lib/i18n';
import { recordFailure } from '../record/recordFailure';
import Notice from '../../components/Notice';
import Scopes from './Scopes';
import DateHierarchy from './DateHierarchy';
import { href, mayLeave } from '../../app/route';
import { changed, shownOnly } from './filtering';
import Slots from '../slots/Slots';
import UpdatesBar from '../realtime/UpdatesBar';
import { pick } from './selection';
import { ResourceCards } from '../dashboard/Dashboard';
import { CreateRecordDialog } from '../record/Form';
import SplitList from './SplitList';
import ListTimeline from './ListTimeline';
import ColumnsMenu from './ColumnsMenu';
import ViewsMenu from './ViewsMenu';
import { type Chosen, choosable, recallChosen, rememberChosen, shownColumns } from './chosenColumns';
import { segment } from '../../lib/ids.ts';
import { ListToolbar } from './ListToolbar';
import { SelectionBar } from './SelectionBar';
import { type Related, useFilterDraft, useListQuery, useQuerySync } from './useListQuery';
import { useListLoad, useListState } from './useListData';
import { useSelection } from './useSelection';

const ListCalendar = lazy(() => import('./ListCalendar'));
const ListMap = lazy(() => import('./ListMap'));
const TreeView = lazy(() => import('./TreeView'));

type Props = {
  resource: Resource;
  resources: Resource[];
  headingInPanel?: boolean;
  onError: (e: unknown) => void;
  /** Set when listing the rows that point at a record, on that record's page. */
  related?: Related;
};

export default function List({ resource, resources, onError, related, headingInPanel }: Props) {
  const listQuery = useListQuery(resource, related);
  const {
    layout, setLayout, group, tableGroup, showGroups, columnDraft, setColumnDraft, query, setQuery, trashed,
    setTrashed, offerSplit, split, offerTimeline, timeline, infinite, board, calendar, date, usualFilters,
    waits, filters, setFilters, conditions, usualScope, scope, setScope, searchable, filterable, narrowed,
    tree, treeView, params, goTo, order, sortBy, removeFilters, clearAppliedFilters, removeCondition, showDate,
    apartFromDate, clearFilters, grid, mapView, layouts, customView, applied,
  } = listQuery;
  const listed = useListState(resource, related, listQuery);
  const {
    data, setData, loading, setLoading, hidden, version, setVersion, calendarRefreshes, setCalendarRefreshes,
    rows, outdated, setOutdated,
  } = listed;
  useQuerySync(resource, related, listQuery);
  const [reordering, setReordering] = useState(false);
  const [distribution, setDistribution] = useState<string>();
  // The chosen rows, from whichever pages they were chosen on.
  const [picked, setPicked] = useState<Row[]>([]);
  // Whether all the matching rows are being fetched, to be picked.
  const [gathering, setGathering] = useState(false);
  const [notice, setNotice] = useState<{ message: NoticeContent; revision: number }>({ message: '', revision: 0 });
  const say = (message: NoticeContent) => setNotice(({ revision }) => ({ message, revision: revision + 1 }));
  const [unfolded, setUnfolded] = useState(false);
  const filterPanelId = useId();
  const table = useRef<HTMLDivElement>(null);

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
  const { facetResult, refreshStatus, interval, stalled } = useListLoad({ resource, related, listQuery, listed, columns, table, gathering, setPicked, onError });
  const selection = useSelection({ resource, related, listQuery, data, rows, picked, setPicked, setGathering, onError });
  const { selected, allSelected, toggle } = selection;
  const filtering = useFilterDraft(resource, listQuery);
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
  const selectable = !board && !calendar && !split && !timeline && !treeView && (trashed ? bin.restore || bin.delete : bulk || canDelete || actionsOn(resource, 'index', parent).length > 0);

  const chartField = hidden.size ? undefined : columns.find((field) => field.key === distribution && field.summarizable);
  const chartUrl = chartField && `${related?.url ?? endpoint(resource)}/summary/${encodeURIComponent(chartField.key)}?${params()}`;

  // Those with a heading to say so.
  const marked = order.filter((o) => columns.some((f) => f.sortable && f.key === o.key));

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
  const cards = grid || (!wide && resource.mobile_card != null && (layouts.length === 1 || mapView));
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
          <ListToolbar {...{ resource, listQuery, filtering, searchable, hasFilters, facetCounts, unfolded, setUnfolded, filterPanelId, onError }}
            inert={covered && wide} />
        )}
        {/* Over the toolbar, or else always there: picking a row doesn't move the table. */}
        {selectable && (!cards || docked) && (
          <SelectionBar {...{ resource, parent, selection, picked, setPicked, gathering, data, trashed, toolbar, docked, bin, bulk, canDelete, onError }}
            onDone={done} />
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
            loadingMore={loading || (data.page !== query.page && !stalled)}
            stalled={stalled}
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
