import type { Field, Row } from '../../api/api';
import { t } from '../../lib/i18n';
import { MenuIcon } from '../../components/Icon';
import { pairsText } from '../values/keyvalue';
import { schemaOf } from '../values/repeater';
import { Value } from '../Value';
import Attachment from '../widgets/Attachment';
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
function ItemsTable({ field, value, recordUrl, address, labels }: { field: Field; value: unknown; recordUrl: string; address: string; labels: Row['_labels'] }) {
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
                <Cell part={p} item={it} recordUrl={recordUrl} address={`${address}.${p.key}`} labels={labels} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The blocks of a `blocks` field on a record's page: one after another, each under the name of its type. */
function BlockList({ field, value, recordUrl, address, labels }: { field: Field; value: unknown; recordUrl: string; address: string; labels: Row['_labels'] }) {
  const blocks = Array.isArray(value) ? (value as Row[]) : [];
  if (!blocks.length) return <>—</>;
  return (
    <ol className="space-y-2">
      {blocks.map((block, i) => {
        const schema = schemaOf(field, String(block.type));
        return (
          <li key={i} className="rounded-md border border-slate-200 p-3">
            <p className="mb-1 flex items-center gap-1.5 text-xs font-semibold text-slate-500">
              {schema?.icon && <MenuIcon icon={schema.icon} />}
              <span className="min-w-0 break-words">{schema ? schema.label : t('values.unavailable_block', { type: String(block.type ?? '') })}</span>
            </p>
            {schema && (
              <dl className="space-y-1 text-sm">
                {(schema.items ?? []).map((p) => (
                  <div key={p.key} className="min-w-0">
                    <dt className="text-xs text-slate-500">{p.label}</dt>
                    <dd className="break-words">
                      <Cell part={p} item={block.data as Row} recordUrl={recordUrl} address={`${address}.${schema.key}.${p.key}`} labels={labels} />
                    </dd>
                  </div>
                ))}
              </dl>
            )}
          </li>
        );
      })}
    </ol>
  );
}

/** The value of a list: a table for a `repeater`, blocks one after another. */
function Items(props: { field: Field; value: unknown; recordUrl: string; address: string; labels: Row['_labels'] }) {
  return props.field.kind === 'blocks' ? <BlockList {...props} /> : <ItemsTable {...props} />;
}

/** One field of one item. Its files and the names of what it points to are under its address. */
function Cell({ part, item, recordUrl, address, labels }: { part: Field; item: Row; recordUrl: string; address: string; labels: Row['_labels'] }) {
  const value = item[part.key];
  if (part.kind === 'repeater' || part.kind === 'blocks') return <Items field={part} value={value} recordUrl={recordUrl} address={address} labels={labels} />;
  if (part.kind === 'file' || part.kind === 'files') {
    const paths = [value ?? []].flat().map(String).filter(Boolean);
    if (!paths.length) return <>—</>;
    return (
      <span className="flex flex-wrap items-center gap-2">
        {paths.map((path) => (
          <Attachment key={path} url={`${recordUrl}/files/${address}?${new URLSearchParams({ path })}`} path={path} locked={part.denied_files?.includes('download')} />
        ))}
      </span>
    );
  }
  // What a `belongs_to` of an item is called comes by id, for the whole list.
  const name = (labels?.[address] as Record<string, unknown> | undefined)?.[String(value)];
  const row = name === undefined ? item : { ...item, _labels: { [part.key]: String(name) } };
  return <Value field={part} row={row} recordUrl={recordUrl} />;
}

export const keyValue: Show = ({ value, large }) => (large ? <PairsTable value={value} /> : <>{pairsText(value)}</>);

export const repeater: Show = ({ field, row, value, recordUrl, large }) =>
  large ? (
    <Items field={field} value={value} recordUrl={recordUrl} address={field.key} labels={row._labels} />
  ) : (
    <>{t(field.kind === 'blocks' ? 'values.block_count' : 'values.item_count', { count: Array.isArray(value) ? value.length : 0 })}</>
  );
