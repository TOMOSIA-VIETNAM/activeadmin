import type { ReactNode } from 'react';
import { type Field, type Row } from '../api/api';
import CopyValue from './widgets/CopyValue';
import Custom, { componentFor } from './Custom';
import { locale } from '../lib/i18n';
import { shows } from './shown';
import { pickTranslation } from './values/translations';

export { moment, textOf } from './shown';

type ValueProps = {
  field: Field;
  row: Row;
  recordUrl: string;
  /** Room to show more, as on the detail page. */
  large?: boolean;
  /** Whether the field's own links and controls should respond. */
  interactive?: boolean;
  copy?: 'table' | 'detail';
  /** A record link wraps the value, leaving field controls beside it. */
  wrap?: (value: ReactNode) => ReactNode;
};

/** How a stored value reads in the table and on the detail page. */
export function Value(given: ValueProps) {
  const { field, copy, wrap } = given;
  let row = given.row;
  // A text for each language reads as the reader's, as far as there is one.
  if (field.translations?.length) {
    const text = pickTranslation(row[field.key], field.translations, locale());
    row = { ...row, [field.key]: text };
  }
  const single = <Single {...given} row={row} />;
  const shown = wrap ? wrap(single) : single;
  if (!copy || !field.copyable || isBlank(row[field.key]) || row._hidden?.includes(field.key)) return shown;
  if (row._formatted?.[field.key] === '') return shown;
  return <CopyValue label={field.label} truncate={copy === 'table'} fallback={String(row[field.key])}>{shown}</CopyValue>;
}

function isBlank(value: unknown): boolean {
  return value === null || value === undefined || value === '' || (Array.isArray(value) && value.length === 0);
}

function Single({ field, row, recordUrl, large, interactive = true }: ValueProps) {
  const value = row[field.key];
  if (isBlank(value)) {
    const own = shows[field.kind]?.blank;
    return own ? <>{own(field)}</> : <span className="text-slate-400">—</span>;
  }
  const formatted = row._formatted?.[field.key];
  if (formatted !== undefined) {
    if (field.as_html) return <span dangerouslySetInnerHTML={{ __html: formatted }} />;
    return <span className={field.kind === 'textarea' ? 'whitespace-pre-wrap' : ''}>{formatted}</span>;
  }
  const show = interactive && componentFor(field)?.show;
  if (show) {
    return <Custom redraw={row} draw={(el) => show(el, value, { field, record: row })} fallback={String(value)} />;
  }
  const props = { field, row, value, recordUrl, large, interactive };
  const shown = shows[field.kind]?.(props);
  if (shown) return shown;
  // A computed field has no kind of its own to show by, so a true or false reads as Yes or No, as a boolean does.
  if (typeof value === 'boolean') return shows.boolean?.(props) ?? <>{String(value)}</>;
  return <>{String(value)}</>;
}
