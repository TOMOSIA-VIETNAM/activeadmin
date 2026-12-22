import { type Field } from '../../api/api';
import { t } from '../../lib/i18n';
import type { Order } from './sort';
import { columnClass, columnData, columnVisibility, groupedColumns, pinnedColumn } from './layout';
import { DistributionButton } from './Distribution';
import { LabelTip } from '../../fields/widgets/FieldHints';

import { HeadingText } from '../../fields/widgets/HeadingText';

type Props = {
  headings: Map<string, Field>;
  columns: Field[];
  showIdentifier: boolean;
  columnSearch: Record<string, string>;
  onColumnSearch: (key: string, value: string) => void;
  /** The columns the rows are sorted by, first to last. */
  marked: Order[];
  /** Whether there is a column of checkboxes. */
  selectable: boolean;
  allSelected: boolean;
  controlsLeft: boolean;
  controlsClass: string;
  onPickAll: () => void;
  onSort: (key: string, adding: boolean) => void;
  onDistribution?: (key: string) => void;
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
      aria-description={field.field_order ? t(`list.order_${field.field_order}`) : undefined}
      onClick={(e) => onSort(field.key, e.shiftKey)}
    >
      {field.label} {by ? (by.descending ? '↓' : '↑') : '↕'}
      {by && marked.length > 1 && <sup className="ms-0.5 text-brand-600">{at + 1}</sup>}
    </button>
  );
}

export function ColumnSearch({ field, value, onSearch }: {
  field: Field;
  value?: string;
  onSearch: Props['onColumnSearch'];
}) {
  const label = t('list.search_column', { field: field.label });
  return <input
    type="search"
    aria-label={label}
    placeholder={label}
    className="input min-w-32"
    value={value ?? ''}
    onChange={(event) => onSearch(field.key, event.target.value)}
  />;
}

/** The head of the table: a checkbox for the page, and a name for each column that sorts when it can. */
export default function ColumnHeads({ columns, headings, showIdentifier, marked, selectable, allSelected, controlsLeft, controlsClass, onPickAll, onSort, columnSearch, onColumnSearch, onDistribution }: Props) {
  const controls = (
    <th scope="col" className={`${controlsClass} bg-slate-50 px-3 py-2`}>
      <span className="sr-only">{t('list.actions')}</span>
    </th>
  );
  const groups = groupedColumns(columns, headings, true);
  const leading = Number(controlsLeft) + Number(selectable) + Number(showIdentifier);
  return (
    <thead className="border-b border-slate-200 bg-slate-50 text-xs text-slate-500">
      {groups.some((group) => group.heading) && (
        <tr>
          {leading > 0 && <td colSpan={leading} />}
          {groups.map(({ heading, fields }) => {
            const classes = columnVisibility(fields[0]);
            return heading ? (
              <th key={fields[0].key} colSpan={fields.length} className={`${classes} border-b border-slate-200 px-3 py-2 font-semibold text-slate-700`}>
                <HeadingText field={heading} />
              </th>
            ) : <td key={fields[0].key} colSpan={fields.length} className={classes} />;
          })}
          {!controlsLeft && <td />}
        </tr>
      )}
      <tr>
        {controlsLeft && controls}
        {selectable && (
          <th className="w-10 px-3 py-2 align-top">
            <input
              type="checkbox"
              className="checkbox"
              aria-label={t('list.select_all')}
              checked={allSelected}
              onChange={onPickAll}
            />
          </th>
        )}
        {showIdentifier && <th className="px-3 py-2 align-top font-medium">ID</th>}
        {columns.map((f) => {
          const by = marked.find((o) => o.key === f.key);
          return (
            <th
              key={f.key}
              {...columnData(f)}
              className={`${columnClass(f)}${f.key === pinnedColumn(columns) ? ' pinned-column' : ''} whitespace-nowrap px-3 py-2 align-top font-medium`}
              aria-description={f.align ? t(`list.column_alignment.${f.align}`) : undefined}
              aria-sort={by ? (by.descending ? 'descending' : 'ascending') : undefined}
            >
              {f.sortable ? (
                <>
                  <SortButton field={f} marked={marked} onSort={onSort} hint className="cursor-pointer select-none hover:text-slate-900" />
                  <LabelTip field={f} withHelp />
                </>
              ) : <>{f.label}<LabelTip field={f} withHelp /></>}
              {f.summarizable && onDistribution && <DistributionButton field={f} onOpen={onDistribution} />}
              {f.searchable_individually && (
                <div className="mt-1">
                  <ColumnSearch field={f} value={columnSearch[f.key]} onSearch={onColumnSearch} />
                </div>
              )}
            </th>
          );
        })}
        {!controlsLeft && controls}
      </tr>
    </thead>
  );
}
