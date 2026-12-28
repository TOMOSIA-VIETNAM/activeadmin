import Icon from '../../components/Icon';
import { DistributionButton } from './Distribution';
import { CardSummaries, TableSummaries } from './Summaries';
import type { ListSummaries } from '../../api/api';
import { Fragment, type ChangeEvent, type MouseEvent, type ReactNode, useCallback, useId, useState } from 'react';
import { groupRuns } from './grouping';
import { type ActionParent, type NoticeContent, endpoint, type Field, type Id, type Resource, type Row, shortId } from '../../api/api';
import { Value } from '../../fields';
import { HeadingText } from '../../fields/widgets/HeadingText';
import { FieldCaption } from '../../fields/widgets/FieldHints';
import { t } from '../../lib/i18n';
import InlineCell from './InlineCell';
import { go, href } from '../../app/route';
import type { Order } from './sort';
import ColumnHeads, { ColumnSearch, SortButton } from './ColumnHeads';
import { cardColumns, columnClass, columnData, columnHeadings, groupedColumns, hiddenColumnSearch, pinnedColumn } from './layout';
import RowActions from './RowActions';
import RecordPreview from './RecordPreview';
import ExpandedRow from './ExpandedRow';
import RecordPicture from '../record/RecordPicture';
import { type Reorder, useRowReorder } from './RowReorder';
import RowMenu, { useMouse } from './RowMenu';
import { relatedRecordPath } from '../record/relatedTrail';
import { segment } from '../../lib/ids.ts';

type Props = {
  resource: Resource;
  resources: Resource[];
  trail?: string[];
  parent?: ActionParent;
  columns: Field[];
  summaries?: ListSummaries;
  showIdentifier: boolean;
  scoped: boolean;
  columnSearch: Record<string, string>;
  onColumnSearch: (key: string, value: string) => void;
  rows?: Row[];
  /** The column the rows are grouped under, with a header for each group. */
  groupBy?: Field;
  cards: boolean;
  grid?: boolean;
  empty: ReactNode;
  marked: Order[];
  onSort: (key: string, adding: boolean) => void;
  onDistribution?: (key: string) => void;
  selection?: {
    ids: Id[];
    all: boolean;
    toggle: (row: Row, event: ChangeEvent<HTMLInputElement>) => void;
    togglePage: () => void;
  };
  bin: { restore: boolean; delete: boolean };
  /** False when this related list may not delete its rows. */
  deletable?: boolean;
  onForget: (row: Row, message?: string) => void;
  onRemove: (row: Row) => void;
  onSaved: () => void;
  onActionDone: (message: NoticeContent) => void;
  rowAction?: (row: Row) => ReactNode;
  reorder?: Reorder;
  onError: (e: unknown) => void;
};

function canEdit(resource: Resource, field: Field, row: Row): boolean {
  return field.inline_editable &&
    !field.readonly &&
    (field.kind !== 'belongs_to' || field.target !== null) &&
    !row._trashed &&
    !row._held_by?.includes(field.key) &&
    !row._hidden?.includes(field.key) &&
    (row._can ?? resource.can).update;
}

/** The table's scrolling box, which says on which sides columns are out of sight. */
function TableScroll({ children }: { children: ReactNode }) {
  const watch = useCallback((box: HTMLDivElement) => {
    const measure = () => {
      const scrolled = Math.abs(box.scrollLeft);
      box.toggleAttribute('data-more-start', scrolled > 1);
      box.toggleAttribute('data-more-end', scrolled + box.clientWidth < box.scrollWidth - 1);
      // The pinned column stops at the controls, when those are pinned on its side.
      const controls = box.querySelector<HTMLElement>('thead th.sticky.start-0');
      box.style.setProperty('--pin-start', `${controls?.offsetWidth ?? 0}px`);
      // Pinned only while it leaves half the table to scroll in: wide controls on a tablet don't.
      const naming = box.querySelector<HTMLElement>('thead th.pinned-column');
      const taken = (controls?.offsetWidth ?? 0) + (naming?.offsetWidth ?? 0);
      box.toggleAttribute('data-pin', naming !== null && taken <= box.clientWidth / 2);
    };
    measure();
    box.addEventListener('scroll', measure, { passive: true });
    const sizes = new ResizeObserver(measure);
    sizes.observe(box);
    const table = box.querySelector('table');
    if (table) sizes.observe(table);
    return () => {
      box.removeEventListener('scroll', measure);
      sizes.disconnect();
    };
  }, []);
  return <div ref={watch} className="overflow-x-auto">{children}</div>;
}

const rowControl = 'a, button, input, select, textarea, label, summary, dialog, form, [contenteditable], [data-row-control]';

function rowBackground(event: MouseEvent<HTMLElement>) {
  const target = event.target;
  return !event.defaultPrevented && target instanceof Element &&
    event.currentTarget.contains(target) && !target.closest(rowControl) &&
    !target.closest('td, dd')?.querySelector('form');
}

/** The table and cards share row selection, links, actions and inline editing. */
export default function Rows({
  columnSearch, onColumnSearch, onDistribution, reorder,
  resource, resources, parent, trail = [], columns, showIdentifier, scoped, rows, groupBy, summaries, cards, grid, empty, marked, onSort, selection, bin, deletable = true, onForget, onRemove, onSaved, onActionDone, rowAction, onError,
}: Props) {
  const headings = columnHeadings(resource.fields);
  const rowReorder = useRowReorder(rows ?? [], resource, reorder);
  const expansionId = useId();
  const [expanded, setExpanded] = useState<Set<Id>>(() => new Set());
  const expandable = resource.expand_row || resource.has_many.some(relation => relation.expandable_on_index);
  const panelId = (row: Row) => `${expansionId}-${encodeURIComponent(row.id)}`;
  const expandedPanel = (row: Row) => expandable && !row._trashed && expanded.has(row.id) && (
    <ExpandedRow id={panelId(row)} {...{ row, resource, resources, trail, onError }} />
  );
  const expandButton = (row: Row) => expandable && !row._trashed && (
    <button type="button" className="btn-icon" aria-expanded={expanded.has(row.id)}
      aria-controls={expanded.has(row.id) ? panelId(row) : undefined}
      aria-label={t(expanded.has(row.id) ? 'row_expansion.collapse' : 'row_expansion.expand', { id: shortId(row.id) })}
      onClick={() => setExpanded(current => {
        const next = new Set(current);
        if (!next.delete(row.id)) next.add(row.id);
        return next;
      })}>
      <span aria-hidden="true">{expanded.has(row.id) ? '▾' : '▸'}</span>
    </button>
  );
  // Groups folded away, named with their column so another grouping starts open.
  const [folded, setFolded] = useState<Set<string>>(new Set());
  const fold = (id: string) => setFolded((now) => {
    const next = new Set(now);
    if (!next.delete(id)) next.add(id);
    return next;
  });
  type Entry = { head: { id: string; start: Id; label: string; count: number; open: boolean }; row?: undefined; index?: undefined }
    | { head?: undefined; row: Row; index: number };
  const entries: Entry[] = [];
  if (groupBy && rows) {
    let at = 0;
    for (const run of groupRuns(groupBy.key, rows, groupBy.options)) {
      const id = `${groupBy.key}:${run.key}`;
      const open = !folded.has(id);
      entries.push({ head: { id, start: run.rows[0].id, label: run.label || t('list.group_none'), count: run.rows.length, open } });
      for (const row of run.rows) {
        if (open) entries.push({ row, index: at });
        at += 1;
      }
    }
  } else {
    rows?.forEach((row, index) => entries.push({ row, index }));
  }
  const mouse = useMouse();
  const base = href(resource.name);
  const rowUrl = (row: Row) => row._record_resource
    ? href(`${row._record_resource}/${segment(row.id)}`)
    : relatedRecordPath(resource, row.id, trail);
  const picture = (row: Row, kind: 'avatar' | 'cover', className: string) => {
    const image = row._images?.[kind];
    return image && <RecordPicture image={image} recordUrl={endpoint(resource, row.id)} kind={kind} className={className} />;
  };
  const describeLink = (row: Row) => t('list.open_record', { id: row.id });
  const hasFieldLink = columns.some((field) => field.link_to_record);
  const recordLink = (row: Row) => (
    <a href={rowUrl(row)} className="font-medium text-brand-600 hover:underline" title={String(row.id)} aria-description={describeLink(row)}>
      #{shortId(row.id)}
    </a>
  );
  // Someone else is editing it.
  const locked = (row: Row) =>
    row._held_by ? (
      <span className="ms-1 inline-flex align-middle text-slate-500" title={t('lock.locked_by', { name: row._held_by })} role="img" aria-label={t('lock.locked_by', { name: row._held_by })}>
        <Icon name="lock" />
      </span>
    ) : null;
  const checkbox = (row: Row) => selection && (
    <input
      type="checkbox"
      className="checkbox"
      aria-label={t('list.select_row', { id: row.id })}
      checked={selection.ids.includes(row.id)}
      onMouseDown={(event) => event.shiftKey && event.preventDefault()}
      onChange={(event) => selection.toggle(row, event)}
    />
  );
  const actions = (row: Row) => (
    <RowActions {...{ resource, parent, row, base, trail, bin, deletable, onForget, onRemove, onActionDone, onError }} view={rowUrl(row)} card={cards} showView={!showIdentifier} extra={rowAction?.(row)} />
  );
  const value = (field: Field, row: Row) => {
    if (field.kind === 'preview') return <RecordPreview recordUrl={endpoint(resource, row.id)} id={row.id} onError={onError} />;
    const legacyLink = !cards && !hasFieldLink && field === columns[0] &&
      field.kind === 'text' && !field.component && !field.protocol && !field.as_html;
    const linked = field.link_to_record || legacyLink;
    return (
      <Value
        field={field}
        row={row}
        recordUrl={endpoint(resource, row.id)}
        interactive={!linked}
        copy={cards ? 'detail' : 'table'}
        wrap={linked ? (shown) => (
          <a href={rowUrl(row)} className={`font-medium hover:underline ${legacyLink ? 'text-slate-900 hover:text-brand-600' : 'text-brand-700'}`} aria-description={describeLink(row)}>
            {shown}
          </a>
        ) : undefined}
      />
    );
  };

  const rowNavigation = (row: Row) => {
    if (!resource.click_row_to_view) return {};
    const open = (event: MouseEvent<HTMLElement>) => {
      if ((event.button !== 0 && event.button !== 1) || event.shiftKey || event.altKey || !rowBackground(event)) return;
      const selected = document.getSelection();
      if (selected?.anchorNode && !selected.isCollapsed && event.currentTarget.contains(selected.anchorNode)) return;
      if (event.button === 1 || event.ctrlKey || event.metaKey) {
        event.preventDefault();
        window.open(rowUrl(row), '_blank', 'noopener');
      } else {
        go(rowUrl(row));
      }
    };
    return {
      onClick: open,
      onAuxClick: open,
      onMouseDown: (event: MouseEvent<HTMLElement>) => {
        // Suppress the browser's autoscroll only on the row's middle-click surface.
        if (event.button === 1 && !event.shiftKey && !event.altKey && rowBackground(event)) event.preventDefault();
      },
    };
  };
  const pointer = resource.click_row_to_view ? ' cursor-pointer' : '';
  const rowState = (row: Row) => ({
    'data-row-tone': row._tone,
    'data-row-picked': row._tone && selection?.ids.includes(row.id) ? '' : undefined,
  });
  const toneLabel = (row: Row) => row._tone && (
    <span className="sr-only">{t(`row_tone.${row._tone}`)}</span>
  );
  const edit = (field: Field, row: Row, className?: string) => (
    <InlineCell
      key={field.key}
      {...{ resource, field, row, onSaved, onError, className }}
      as={cards ? 'div' : 'td'}
    />
  );

  const searches = columns.filter((field) => field.searchable_individually);
  // Keep a search editable even when its table column is hidden at this width.
  const separateSearches = (cards ? searches : searches.filter((field) => field.visible_from)).map((field) => (
    <div key={field.key} className={cards ? 'px-3 py-2' : `px-3 py-2 ${hiddenColumnSearch(field)}`}>
      <ColumnSearch field={field} value={columnSearch[field.key]} onSearch={onColumnSearch} />
    </div>
  ));

  if (cards) {
    const fields = (grid || scoped ? columns : cardColumns(columns, resource.mobile_card ?? []))
      .filter((field) => field.kind !== 'preview');
    const distributions = onDistribution && fields.filter((field) => field.summarizable).map((field) => (
      <DistributionButton key={field.key} field={field} onOpen={onDistribution} labeled />
    ));
    const chartButtons = distributions && distributions.length > 0 && (
      <div className="flex flex-wrap gap-2 border-b border-slate-200 px-3 py-2">{distributions}</div>
    );
    if (!rows?.length) return <>{separateSearches}{chartButtons}{rows && empty}<CardSummaries columns={columns} data={summaries} /></>;
    const preview = columns.find((field) => field.kind === 'preview');
    const sortable = fields.filter((field) => field.sortable);
    return (
      <>
        {separateSearches}
        {chartButtons}
        {(selection || sortable.length > 0) && (
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-slate-200 px-3 py-2">
            {selection && (
              <label className="flex min-h-10 cursor-pointer items-center gap-2 text-sm">
                <input type="checkbox" className="checkbox" checked={selection.all} onChange={selection.togglePage} />
                {t('list.select_page')}
              </label>
            )}
            {sortable.length > 0 && (
              <div role="group" aria-label={t('list.sort_by')} className="flex flex-wrap items-center gap-2">
                <span className="text-xs font-medium text-slate-500">{t('list.sort_by')}</span>
                {sortable.map((field) => (
                  <SortButton key={field.key} {...{ field, marked, onSort }} className="btn whitespace-normal wrap-anywhere" />
                ))}
              </div>
            )}
          </div>
        )}
        <ul className={grid ? 'grid gap-3 bg-slate-50 p-3 sm:grid-cols-2 xl:grid-cols-3' : 'space-y-2 bg-slate-50 p-2'}>
          {rows.map((row, index) => (
            <li key={row.id} className={`min-w-0 rounded-md border border-slate-200 bg-white px-3 py-2${pointer}`} {...rowState(row)} {...rowNavigation(row)} {...rowReorder.dropProps(index)}>
              {toneLabel(row)}
              <div className="flex min-h-10 flex-wrap items-center justify-between gap-x-2">
                <div className="flex min-w-0 items-center gap-2 wrap-anywhere">
                  {selection && <label className="-ml-2 grid size-10 shrink-0 cursor-pointer place-items-center">{checkbox(row)}</label>}
                  {expandButton(row)}
                  {picture(row, 'avatar', 'size-9 shrink-0 rounded-full object-cover')}
                  {grid ? <>{locked(row)}</> : showIdentifier && <>{row._title ? (
                    <a href={rowUrl(row)} className="min-w-0 font-medium text-brand-600 hover:underline" aria-description={describeLink(row)}>{String(row._title)}</a>
                  ) : recordLink(row)}{locked(row)}</>}
                  {preview && !row._hidden?.includes(preview.key) && value(preview, row)}
                </div>
                {reorder ? <div className="flex flex-wrap items-center gap-1">{rowReorder.controls(row, index)}{actions(row)}</div> : actions(row)}
              </div>
              {!grid && picture(row, 'cover', 'my-2 h-28 w-full rounded-md object-cover')}
              {grid && <a href={rowUrl(row)} className="block space-y-2 rounded-md py-2 text-slate-900 hover:text-brand-700"
                aria-description={describeLink(row)}>
                {row._grid?.cover ? <img src={row._grid.cover} alt="" loading="lazy" referrerPolicy="no-referrer"
                  className="aspect-video w-full rounded-md bg-slate-100 object-cover" />
                  : picture(row, 'cover', 'aspect-video w-full rounded-md object-cover')}
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <h3 className="min-w-0 font-semibold wrap-anywhere">{row._grid?.title.trim() || `#${shortId(row.id)}`}</h3>
                  {row._grid?.badge && <span className="rounded bg-slate-100 px-2 py-0.5 text-xs text-slate-700">{row._grid.badge}</span>}
                </div>
                {row._grid?.body && <p className="text-sm whitespace-pre-line wrap-anywhere text-slate-600">{row._grid.body}</p>}
              </a>}
              {!grid && groupedColumns(fields.filter((field) => !row._hidden?.includes(field.key)), headings).map((group) => (
                <div key={group.fields[0].key}>
                  {group.heading && (
                    <div role="heading" aria-level={2} className="border-b border-slate-100 py-2 text-sm font-semibold text-slate-700">
                      <HeadingText field={group.heading} />
                    </div>
                  )}
                  <dl className="divide-y divide-slate-100 text-sm">
                    {group.fields.map((field) => (
                      <div key={field.key} className="grid min-w-0 grid-cols-[minmax(0,1fr)_minmax(0,2fr)] items-center gap-3 py-2 wrap-anywhere">
                        <dt className="text-slate-500"><FieldCaption field={field} /></dt>
                        <dd className="min-w-0" data-row-control={field.component ? true : undefined}>
                          {canEdit(resource, field, row) ? edit(field, row) : value(field, row)}
                        </dd>
                      </div>
                    ))}
                  </dl>
                </div>
              ))}
              {expandedPanel(row)}
            </li>
          ))}
        </ul>
        <CardSummaries columns={columns} data={summaries} />
      </>
    );
  }

  const controlsLeft = resource.row_controls?.placement === 'left';
  const controlsClass = resource.row_controls?.floating === false
    ? ''
    : `sticky z-10 ${controlsLeft ? 'start-0' : 'end-0'}`;
  // On hover: a narrow cell with a button that opens them. A touch screen can't hover, so it shows them.
  const tucked = resource.row_controls?.on_hover && mouse;
  const controls = (row: Row, index: number) => {
    const images = row._images && <span className="me-2 inline-flex shrink-0 items-center gap-1 align-middle">
      {picture(row, 'avatar', 'size-7 shrink-0 rounded-full object-cover')}
      {picture(row, 'cover', 'h-7 w-12 shrink-0 rounded object-cover')}
    </span>;
    // The menu button is a block of its own, so it goes in a row with the pictures rather than under them.
    const narrow = tucked && !row._images;
    return (
      <td className={`list-row-controls ${controlsClass} ${narrow ? 'w-11 min-w-11 text-center' : `px-3 ${controlsLeft ? 'text-start' : 'text-end'}`} whitespace-nowrap bg-white py-1 group-hover/row:bg-slate-50`}>
        {toneLabel(row)}
        {tucked ? (
          <div className="flex items-center justify-center gap-2">
            {images}
            {rowReorder.controls(row, index)}
            <RowMenu id={row.id} right={!controlsLeft}>{actions(row)}</RowMenu>
          </div>
        ) : (
          <>
            {images}
            {rowReorder.controls(row, index)}
            {actions(row)}
          </>
        )}
      </td>
    );
  };

  const density = resource.density ?? 'normal';
  const pinned = pinnedColumn(columns);
  const columnSpan = columns.length + 1 + Number(Boolean(selection)) + Number(showIdentifier);
  return (
    <TableScroll>
      {separateSearches}
      <table
        className="w-full text-start text-sm"
        data-density={density}
        aria-description={t(`list.density.${density}`)}
      >
        <ColumnHeads
          {...{ columns, headings, marked, onSort, columnSearch, onColumnSearch, controlsLeft, controlsClass, showIdentifier, onDistribution }}
          selectable={!!selection}
          allSelected={selection?.all ?? false}
          onPickAll={() => selection?.togglePage()}
        />
        <tbody className="divide-y divide-slate-100">
          {entries.map((entry) => entry.head ? (
            <tr key={`group:${entry.head.start}`} className="bg-slate-50">
              <th scope="colgroup" colSpan={columnSpan} className="px-3 py-1.5 text-start font-semibold text-slate-700">
                <button type="button" className="flex items-center gap-2" aria-expanded={entry.head.open}
                  aria-label={t('list.group_count', { group: entry.head.label, count: entry.head.count })} onClick={() => fold(entry.head.id)}>
                  <span aria-hidden="true" className="inline-block w-3 text-slate-400">{entry.head.open ? '▾' : '▸'}</span>
                  {entry.head.label}
                  <span className="rounded-full bg-slate-200 px-2 text-xs font-normal text-slate-600">{entry.head.count}</span>
                </button>
              </th>
            </tr>
          ) : ((row: Row, index: number) => {
            const panel = expandedPanel(row);
            return <Fragment key={row.id}>
            <tr className={`list-row group/row hover:bg-slate-50${pointer}`} {...rowState(row)} {...rowNavigation(row)} {...rowReorder.dropProps(index)}>
              {controlsLeft && controls(row, index)}
              {selection && <td className="px-3 py-1.5">{checkbox(row)}</td>}
              {showIdentifier && <td className="whitespace-nowrap px-3 py-1.5">{recordLink(row)}{locked(row)}</td>}
              {columns.map((field) => {
                const classes = `${columnClass(field)}${field.key === pinned ? ' pinned-column' : ''}`;
                if (canEdit(resource, field, row)) return edit(field, row, classes);
                if (row._hidden?.includes(field.key)) return <td key={field.key} className={classes} {...columnData(field)} />;
                const nowrap = ['datetime', 'date', 'time'].includes(field.kind) ? 'whitespace-nowrap' : '';
                return (
                  <td key={field.key} className={`${classes} max-w-xs truncate px-3 py-1.5 ${nowrap}`} {...columnData(field)} data-row-control={field.component ? true : undefined}>
                    {field.align && field.bar ? <span className="inline-block max-w-full">{value(field, row)}</span> : value(field, row)}
                  </td>
                );
              })}
              {!controlsLeft && controls(row, index)}
            </tr>
            {panel && <tr><td colSpan={columnSpan}>{panel}</td></tr>}
            </Fragment>;
          })(entry.row, entry.index))}
          {rows?.length === 0 && <tr><td colSpan={columnSpan}>{empty}</td></tr>}
        </tbody>
        <TableSummaries {...{ columns, controlsLeft, showIdentifier }} selectable={!!selection} data={summaries} />
      </table>
    </TableScroll>
  );
}
