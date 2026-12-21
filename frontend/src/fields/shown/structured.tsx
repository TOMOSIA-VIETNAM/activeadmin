import type { Field, Row } from '../../api/api';
import { t } from '../../lib/i18n';
import { pairsText } from '../values/keyvalue';
import { Value } from '../Value';
import type { Show } from './types';

/** The pairs of a `key_value` field on a record's page. */
function PairsTable({ value }: { value: unknown }) {
  const pairs = value && typeof value === 'object' ? Object.entries(value as Record<string, unknown>) : [];
  if (!pairs.length) return <>—</>;
  return (
    <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 text-sm">
      {pairs.map(([key, v]) => (
        <div key={key} className="contents">
          <dt className="text-slate-500">{key}</dt>
          <dd className="break-words">{String(v ?? '')}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The items of a `repeater` field on a record's page: a table, a column for each of their fields. */
function ItemsTable({ field, value, recordUrl }: { field: Field; value: unknown; recordUrl: string }) {
  const parts = field.items ?? [];
  const items = Array.isArray(value) ? (value as Row[]) : [];
  if (!items.length) return <>—</>;
  return (
    <table className="w-full text-start text-sm">
      <thead>
        <tr className="text-xs text-slate-500">
          {parts.map((p) => (
            <th key={p.key} className="pb-1 pe-3 font-medium">
              {p.label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody className="divide-y divide-slate-100">
        {items.map((it, i) => (
          <tr key={i}>
            {parts.map((p) => (
              <td key={p.key} className="py-1 pe-3 align-top">
                <Value field={p} row={it} recordUrl={recordUrl} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export const keyValue: Show = ({ value, large }) => (large ? <PairsTable value={value} /> : <>{pairsText(value)}</>);

export const repeater: Show = ({ field, value, recordUrl, large }) =>
  large ? (
    <ItemsTable field={field} value={value} recordUrl={recordUrl} />
  ) : (
    <>{t('values.item_count', { count: Array.isArray(value) ? value.length : 0 })}</>
  );
