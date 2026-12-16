import type { ChangeEvent, ReactNode } from 'react';
import { endpoint, type Field, type Id, type Resource, type Row, shortId } from '../api';
import { Value } from '../fields';
import { t } from '../i18n';
import InlineCell from '../InlineCell';
import { href } from '../route';
import type { Order } from '../sort';
import ColumnHeads, { ColumnSearch, SortButton } from './ColumnHeads';
import { cardColumns, columnVisibility, hiddenColumnSearch } from './layout';
import RowActions from './RowActions';
import { withTrail } from '../relatedTrail';

type Props = {
  resource: Resource;
  trail?: string[];
  columns: Field[];
  columnSearch: Record<string, string>;
  onColumnSearch: (key: string, value: string) => void;
  rows?: Row[];
  cards: boolean;
  empty: ReactNode;
  marked: Order[];
  onSort: (key: string, adding: boolean) => void;
  selection?: {
    ids: Id[];
    all: boolean;
    toggle: (row: Row, event: ChangeEvent<HTMLInputElement>) => void;
    togglePage: () => void;
  };
  bin: { restore: boolean; delete: boolean };
  onForget: (row: Row) => void;
  onRemove: (row: Row) => void;
  onSaved: () => void;
  onError: (e: unknown) => void;
};

function canEdit(resource: Resource, field: Field, row: Row): boolean {
  return field.inline_editable &&
    !field.readonly &&
    (field.kind !== 'belongs_to' || field.target !== null) &&
    !row._trashed &&
    !row._locked?.includes(field.key) &&
    !row._hidden?.includes(field.key) &&
    (row._can ?? resource.can).update;
}

/** The table and cards share row selection, links, actions and inline editing. */
export default function Rows({
  columnSearch, onColumnSearch,
  resource, trail = [], columns, rows, cards, empty, marked, onSort, selection, bin, onForget, onRemove, onSaved, onError,
}: Props) {
  const base = href(resource.name);
  const recordLink = (row: Row) => (
    <a href={withTrail(`${base}/${row.id}`, trail)} className="font-medium text-brand-600 hover:underline" title={String(row.id)}>
      #{shortId(row.id)}
    </a>
  );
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
    <RowActions {...{ resource, row, base, trail, bin, onForget, onRemove, onError }} card={cards} />
  );
  const value = (field: Field, row: Row) => <Value field={field} row={row} recordUrl={endpoint(resource, row.id)} />;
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
    if (!rows?.length) return <>{separateSearches}{rows && empty}</>;
    const fields = cardColumns(columns, resource.mobile_card ?? []);
    const sortable = fields.filter((field) => field.sortable);
    return (
      <>
        {separateSearches}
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
        <ul className="space-y-2 bg-slate-50 p-2">
          {rows.map((row) => (
            <li key={row.id} className="min-w-0 rounded-md border border-slate-200 bg-white px-3 py-2">
              <div className="flex min-h-10 flex-wrap items-center justify-between gap-x-2">
                <div className="flex min-w-0 items-center gap-2 wrap-anywhere">
                  {selection && <label className="-ml-2 grid size-10 shrink-0 cursor-pointer place-items-center">{checkbox(row)}</label>}
                  {recordLink(row)}
                </div>
                {actions(row)}
              </div>
              <dl className="divide-y divide-slate-100 text-sm">
                {fields.filter((field) => !row._hidden?.includes(field.key)).map((field) => (
                  <div key={field.key} className="grid min-w-0 grid-cols-[minmax(0,1fr)_minmax(0,2fr)] items-center gap-3 py-2 wrap-anywhere">
                    <dt className="text-slate-500">{field.label}</dt>
                    <dd className="min-w-0">{canEdit(resource, field, row) ? edit(field, row) : value(field, row)}</dd>
                  </div>
                ))}
              </dl>
            </li>
          ))}
        </ul>
      </>
    );
  }

  return (
    <div className="overflow-x-auto">
      {separateSearches}
      <table className="w-full text-left text-sm">
        <ColumnHeads
          {...{ columns, marked, onSort, columnSearch, onColumnSearch }}
          selectable={!!selection}
          allSelected={selection?.all ?? false}
          onPickAll={() => selection?.togglePage()}
        />
        <tbody className="divide-y divide-slate-100">
          {rows?.map((row) => (
            <tr key={row.id} className="group/row hover:bg-slate-50">
              {selection && <td className="px-3 py-1.5">{checkbox(row)}</td>}
              <td className="px-3 py-1.5">{recordLink(row)}</td>
              {columns.map((field) => {
                const visibility = columnVisibility(field);
                if (canEdit(resource, field, row)) return edit(field, row, visibility);
                if (row._hidden?.includes(field.key)) return <td key={field.key} className={visibility} />;
                const align = ['number', 'money', 'aggregate'].includes(field.kind) && !field.bar ? 'text-right' : '';
                const nowrap = ['datetime', 'date', 'time'].includes(field.kind) ? 'whitespace-nowrap' : '';
                return (
                  <td key={field.key} className={`${visibility} max-w-xs truncate px-3 py-1.5 ${align} ${nowrap}`}>
                    {field === columns[0] && field.kind === 'text' && !field.component ? (
                      <a href={withTrail(`${base}/${row.id}`, trail)} className="font-medium text-slate-900 hover:text-brand-600 hover:underline">
                        {value(field, row)}
                      </a>
                    ) : value(field, row)}
                  </td>
                );
              })}
              <td className="sticky right-0 whitespace-nowrap bg-white px-3 py-1 text-right group-hover/row:bg-slate-50">
                {actions(row)}
              </td>
            </tr>
          ))}
          {rows?.length === 0 && <tr><td colSpan={columns.length + (selection ? 3 : 2)}>{empty}</td></tr>}
        </tbody>
      </table>
    </div>
  );
}
