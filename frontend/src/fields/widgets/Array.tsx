import { useState } from 'react';
import type { Field } from '../../api/api';
import { t } from '../../lib/i18n';
import type { Take } from '../inputs/types';
import type { Show } from '../shown/types';
import { arrayColumns, arrayRows, cellWords } from '../values/array';

function ArrayTable({ field, rows }: { field: Field; rows: ReturnType<typeof arrayRows> }) {
  const [requested, setPage] = useState(1);
  const columns = arrayColumns(field, rows);
  if (!rows.length) return <span className="text-slate-500">{t('array.empty')}</span>;
  const size = field.array?.rows_per_page ?? 10;
  const last = Math.ceil(rows.length / size);
  const page = Math.min(requested, last);
  const start = size * (page - 1);
  return (
    <div className="space-y-2">
      <div className="overflow-x-auto rounded border border-slate-200">
        <table className="w-full divide-y divide-slate-200 text-start text-sm" aria-label={field.label}>
          <thead className="bg-slate-50 text-slate-700">
            <tr>
              <th scope="col" className="w-10 px-2 py-1.5">#</th>
              {columns.map(({ key, label }) => <th key={key} scope="col" className="px-2 py-1.5">{label}</th>)}
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {rows.slice(start, start + size).map((row, index) => (
              <tr key={start + index}>
                <th scope="row" className="px-2 py-1.5 font-normal text-slate-500">{start + index + 1}</th>
                {columns.map(({ key }) => (
                  <td key={key} className="max-w-xs px-2 py-1.5 wrap-anywhere">
                    {cellWords(Object.hasOwn(row, key) ? row[key] : undefined)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {last > 1 && (
        <div className="flex flex-wrap items-center gap-2 text-sm">
          <button type="button" className="btn" disabled={page <= 1} onClick={() => setPage(page - 1)}>{t('actions.previous')}</button>
          <span role="status">{t('array.page', { page, last })}</span>
          <button type="button" className="btn" disabled={page >= last} onClick={() => setPage(page + 1)}>{t('actions.next')}</button>
        </div>
      )}
    </div>
  );
}

export const arrayInput: Take = ({ field, controlId, value, onChange }) => (
  <div className="space-y-2">
    <label className="block space-y-1 text-xs text-slate-600">
      <span>{t('array.edit')}</span>
      <textarea id={controlId ?? field.key} name={field.key} className="input min-h-24 font-mono"
        value={typeof value === 'string' ? value : value == null ? '' : JSON.stringify(value, null, 2)}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
    <ArrayTable field={field} rows={arrayRows(value)} />
  </div>
);

export const arrayValue: Show = ({ field, value, large }) => {
  const rows = arrayRows(value);
  return large ? <ArrayTable field={field} rows={rows} /> : <>{t('array.count', { count: rows.length })}</>;
};

arrayValue.blank = () => t('array.empty');
