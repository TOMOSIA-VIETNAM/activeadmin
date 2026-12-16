import { type Field, type Row } from '../api/api';
import Custom, { componentFor } from './Custom';
import { shows } from './shown';

export { moment, textOf } from './shown';

type ValueProps = {
  field: Field;
  row: Row;
  recordUrl: string;
  /** Room to show more, as on the detail page. */
  large?: boolean;
  /** Whether the field's own links and controls should respond. */
  interactive?: boolean;
};

/** How a stored value reads in the table and on the detail page. */
export function Value({ field, row, recordUrl, large, interactive = true }: ValueProps) {
  const value = row[field.key];
  if (value === null || value === undefined || value === '' || (Array.isArray(value) && value.length === 0)) {
    const own = shows[field.kind]?.blank;
    return own ? <>{own(field)}</> : <span className="text-slate-400">—</span>;
  }
  const formatted = row._formatted?.[field.key];
  if (formatted !== undefined) {
    return <span className={field.kind === 'textarea' ? 'whitespace-pre-wrap' : ''}>{formatted}</span>;
  }
  const show = interactive && componentFor(field)?.show;
  if (show) {
    return <Custom redraw={row} draw={(el) => show(el, value, { field, record: row })} fallback={String(value)} />;
  }
  return shows[field.kind]?.({ field, row, value, recordUrl, large, interactive }) ?? <>{String(value)}</>;
}
