import { type Field } from '../api';
import { t } from '../i18n';
import type { Order } from '../sort';
import { columnVisibility } from './layout';

type Props = {
  columns: Field[];
  /** The columns the rows are sorted by, first to last. */
  marked: Order[];
  /** Whether there is a column of checkboxes. */
  selectable: boolean;
  allSelected: boolean;
  controlsLeft: boolean;
  controlsClass: string;
  onPickAll: () => void;
  onSort: (key: string, adding: boolean) => void;
};

type SortProps = Pick<Props, 'marked' | 'onSort'> & { field: Field; className: string; hint?: boolean };

export function SortButton({ field, marked, onSort, className, hint }: SortProps) {
  const at = marked.findIndex((o) => o.key === field.key);
  const by = marked[at];
  return (
    <button
      type="button"
      className={className}
      title={hint ? t('list.sort_hint') : undefined}
      onClick={(e) => onSort(field.key, e.shiftKey)}
    >
      {field.label} {by ? (by.descending ? '↓' : '↑') : '↕'}
      {by && marked.length > 1 && <sup className="ml-0.5 text-brand-600">{at + 1}</sup>}
    </button>
  );
}

/** The head of the table: a checkbox for the page, and a name for each column that sorts when it can. */
export default function ColumnHeads({ columns, marked, selectable, allSelected, controlsLeft, controlsClass, onPickAll, onSort }: Props) {
  const controls = (
    <th scope="col" className={`${controlsClass} bg-slate-50 px-3 py-2`}>
      <span className="sr-only">{t('list.actions')}</span>
    </th>
  );
  return (
    <thead className="border-b border-slate-200 bg-slate-50 text-xs text-slate-500">
      <tr>
        {controlsLeft && controls}
        {selectable && (
          <th className="w-10 px-3 py-2">
            <input
              type="checkbox"
              className="checkbox"
              aria-label={t('list.select_all')}
              checked={allSelected}
              onChange={onPickAll}
            />
          </th>
        )}
        <th className="px-3 py-2 font-medium">ID</th>
        {columns.map((f) => {
          const by = marked.find((o) => o.key === f.key);
          return (
            <th
              key={f.key}
              className={`${columnVisibility(f)} whitespace-nowrap px-3 py-2 font-medium ${(['number', 'money', 'aggregate'].includes(f.kind) && !f.bar) ? 'text-right' : ''}`}
              aria-sort={by ? (by.descending ? 'descending' : 'ascending') : undefined}
            >
              {f.sortable ? (
                <SortButton field={f} marked={marked} onSort={onSort} hint className="cursor-pointer select-none hover:text-slate-900" />
              ) : (
                f.label
              )}
            </th>
          );
        })}
        {!controlsLeft && controls}
      </tr>
    </thead>
  );
}
