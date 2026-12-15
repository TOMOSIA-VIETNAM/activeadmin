import { lazy, Suspense } from 'react';
import { type Field, type Row, type Id, shortId } from './api';
import Attachment from './Attachment';
import { showTime } from './clock';
import { instantOf } from './datetime';
import { pairsText } from './keyvalue';
import { currencyOf, placesOf, showMoney } from './money';
import { pill } from './tones';
import Custom, { componentFor } from './Custom';
import { locale, t } from './i18n';
import ProgressBar from './ProgressBar';
import { href } from './route';

// The editor is bigger than the rest of the panel: fetch it only when needed.
const MarkdownView = lazy(() => import('./MarkdownView'));

/** The words of some HTML. Parsing this way runs nothing. */
export const textOf = (html: string) =>
  new DOMParser().parseFromString(html.replace(/<(br|\/div|\/p|\/li|\/h\d)>/g, '$& '), 'text/html').body.textContent ?? '';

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
    <table className="w-full text-left text-sm">
      <thead>
        <tr className="text-xs text-slate-500">
          {parts.map((p) => (
            <th key={p.key} className="pb-1 pr-3 font-medium">
              {p.label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody className="divide-y divide-slate-100">
        {items.map((it, i) => (
          <tr key={i}>
            {parts.map((p) => (
              <td key={p.key} className="py-1 pr-3 align-top">
                <Value field={p} row={it} recordUrl={recordUrl} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

type ValueProps = {
  field: Field;
  row: Row;
  recordUrl: string;
  /** Room to show more, as on the detail page. */
  large?: boolean;
};

/** A date and time as the panel writes it; seconds would only widen a column. */
export const moment = (value: string) =>
  instantOf(value).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

/** How a stored value reads in the table and on the detail page. */
export function Value({ field, row, recordUrl, large }: ValueProps) {
  const value = row[field.key];
  if (value === null || value === undefined || value === '' || (Array.isArray(value) && value.length === 0)) {
    return <span className="text-slate-400">—</span>;
  }
  const formatted = row._formatted?.[field.key];
  if (formatted !== undefined) {
    return <span className={field.kind === 'textarea' ? 'whitespace-pre-wrap' : ''}>{formatted}</span>;
  }
  const show = componentFor(field)?.show;
  if (show) {
    return <Custom redraw={row} draw={(el) => show(el, value, { field, record: row })} fallback={String(value)} />;
  }
  switch (field.kind) {
    case 'number': {
      if (field.bar) return <ProgressBar bar={field.bar} value={Number(value)} label={field.label} large={large} />;
      return <span className="tabular-nums">{Number(value).toLocaleString(locale())}</span>;
    }
    case 'money': {
      const currency = currencyOf(field, row);
      if (!currency) break;
      return <span className="tabular-nums">{showMoney(Number(value), currency, placesOf(field, currency), locale())}</span>;
    }
    case 'aggregate': {
      const figure = <span className="tabular-nums">{Number(value).toLocaleString(locale())}</span>;
      const { tally } = field;
      if (!tally?.to) return figure;
      const to =
        tally.to === 'list'
          ? `${href(tally.resource)}?${new URLSearchParams({ [`f.${tally.key}`]: String(row.id), scope: '', defaults: '0' })}`
          : // The record's own page lists what was counted.
            href(`${recordUrl.split('/').slice(-2).join('/')}`);
      return (
        <a href={to} className="text-brand-600 hover:underline">
          {figure}
        </a>
      );
    }
    case 'boolean':
      return <>{t(value ? 'values.true_label' : 'values.false_label')}</>;
    case 'datetime':
      return <>{moment(String(value))}</>;
    case 'select': {
      const at = field.options.findIndex((o) => o.value === value);
      return (
        <span className={`rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset ${pill(field, String(value))}`}>
          {field.options[at]?.label ?? String(value)}
        </span>
      );
    }
    case 'belongs_to':
      // No target: the user may not see what this points to.
      if (!field.target) return <>#{String(value)}</>;
      return (
        <a href={href(`${field.target.resource}/${value}`)} className="text-brand-600 hover:underline">
          {row._labels?.[field.key] ?? `#${value}`}
        </a>
      );
    case 'file':
      return <Attachment url={`${recordUrl}/files/${field.key}`} path={String(value)} large={large} />;
    case 'files':
      if (!Array.isArray(value)) return <>{String(value)}</>;
      return (
        <span className="flex flex-wrap items-center gap-2">
          {value.map(String).map((path) => (
            <Attachment key={path} url={`${recordUrl}/files/${field.key}?${new URLSearchParams({ path })}`} path={path} large={large} />
          ))}
        </span>
      );
    case 'many_to_many': {
      const names = row._labels?.[field.key];
      return (
        <span className="flex flex-wrap gap-1">
          {(value as Id[]).map((id, i) => {
            const chip = 'rounded-full bg-slate-100 px-2 py-0.5 text-xs';
            const name = Array.isArray(names) ? names[i] : `#${shortId(id)}`;
            return field.target ? (
              <a key={id} href={href(`${field.target.resource}/${id}`)} className={`${chip} text-brand-600 hover:underline`}>
                {name}
              </a>
            ) : (
              <span key={id} className={chip}>{name}</span>
            );
          })}
        </span>
      );
    }
    case 'rich_text':
      // The server has already cleaned it.
      return large ? (
        <div className="rich-text" dangerouslySetInnerHTML={{ __html: String(value) }} />
      ) : (
        <>{textOf(String(value))}</>
      );
    case 'textarea':
      return <span className="whitespace-pre-wrap">{String(value)}</span>;
    case 'markdown':
      return large ? (
        <Suspense fallback={<span className="text-slate-400">{t('app.loading')}</span>}>
          <MarkdownView text={String(value)} />
        </Suspense>
      ) : (
        <>{String(value)}</>
      );
    case 'key_value':
      return large ? <PairsTable value={value} /> : <>{pairsText(value)}</>;
    case 'repeater':
      return large ? <ItemsTable field={field} value={value} recordUrl={recordUrl} /> : <>{t('values.item_count', { count: Array.isArray(value) ? value.length : 0 })}</>;
    case 'code':
      return large ? (
        <pre className="overflow-x-auto rounded-md bg-slate-50 p-3 font-mono text-xs">{String(value)}</pre>
      ) : (
        <code className="font-mono text-xs">{String(value)}</code>
      );
    case 'date':
      // Without a time, `new Date` would read it as UTC and may show the day before.
      return <>{new Date(`${value}T00:00:00`).toLocaleDateString(locale())}</>;
    case 'tags':
      if (!Array.isArray(value)) return <>{String(value)}</>;
      return (
        <span className={`inline-flex flex-wrap gap-1 ${value.length > 1 ? 'min-w-40' : ''}`}>
          {value.map((tag) => (
            <span key={String(tag)} className="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">
              {String(tag)}
            </span>
          ))}
        </span>
      );
    case 'time':
      return <span className="tabular-nums">{showTime(String(value), locale())}</span>;
    case 'email':
      return <a href={`mailto:${value}`} className="text-brand-600 hover:underline">{String(value)}</a>;
    case 'text':
      if (!field.protocol) return <>{String(value)}</>;
      return <a href={`${field.protocol}:${value}`} className="text-brand-600 hover:underline">{String(value)}</a>;
    case 'multi_select':
      if (!Array.isArray(value)) return <>{String(value)}</>;
      return (
        <span className={`inline-flex flex-wrap gap-1 ${value.length > 1 ? 'min-w-40' : ''}`}>
          {value.map(String).map((chosen) => (
            <span key={chosen} className={`rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset ${pill(field, chosen)}`}>
              {field.options.find((o) => o.value === chosen)?.label ?? chosen}
            </span>
          ))}
        </span>
      );
    case 'json':
      return <pre className="overflow-x-auto text-xs">{JSON.stringify(value, null, 2)}</pre>;
    default:
      return <>{String(value)}</>;
  }
}
