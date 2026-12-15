import { type Field } from '../api';
import { t } from '../i18n';

type Props = {
  columns: Field[];
  /** The columns the rows are sorted by, first to last. */
  marked: { key: string; descending: boolean }[];
  /** Whether there is a column of checkboxes. */
  selectable: boolean;
  allSelected: boolean;
  onPickAll: () => void;
  onSort: (key: string, adding: boolean) => void;
};

/** The head of the table: a checkbox for the page, and a name for each column that sorts when it can. */
export default function ColumnHeads({ columns, marked, selectable, allSelected, onPickAll, onSort }: Props) {
  return (
    <thead className="border-b border-slate-200 bg-slate-50 text-xs text-slate-500">
      <tr>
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
          const at = marked.findIndex((o) => o.key === f.key);
          const by = marked[at];
          return (
            <th
              key={f.key}
              className={`whitespace-nowrap px-3 py-2 font-medium ${(['number', 'money', 'aggregate'].includes(f.kind) && !f.bar) ? 'text-right' : ''}`}
              aria-sort={by ? (by.descending ? 'descending' : 'ascending') : undefined}
            >
              {f.sortable ? (
                <button
                  type="button"
                  className="cursor-pointer select-none hover:text-slate-900"
                  title={t('list.sort_hint')}
                  onClick={(e) => onSort(f.key, e.shiftKey)}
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
  );
}
