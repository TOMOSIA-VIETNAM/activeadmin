import type { ReactNode } from 'react';
import { type CardCell, type Id, type ListCard, type Resource, type TableCard, endpoint, shortId } from '../../api/api';
import Icon from '../../components/Icon';
import { locale, t } from '../../lib/i18n';
import { href } from '../../app/route';
import { Value } from '../../fields/Value';
import { segment } from '../../lib/ids.ts';

const spacing = {
  tight: 'py-1.5',
  normal: 'py-2.5',
  relaxed: 'py-4',
} satisfies Record<TableCard['density'], string>;

function RecordLink({ resource, id, children }: { resource: string; id: Id; children?: ReactNode }) {
  const name = t('dashboard.open_record', { id: shortId(id) });
  return (
    <a
      href={href(`${resource}/${segment(id)}`)}
      aria-label={children == null ? name : undefined}
      className="font-medium text-brand-600 after:absolute after:inset-0 after:content-[''] hover:underline focus-visible:after:outline-2 focus-visible:after:-outline-offset-2"
    >
      {children ?? (
        <span className="absolute top-1/2 end-3 -translate-y-1/2"><Icon name="eye" /></span>
      )}
    </a>
  );
}

function Empty({ text }: { text: string }) {
  return <p className="mt-3 text-sm text-slate-500">{text}</p>;
}

function cellText(cell: CardCell): string {
  if (typeof cell === 'number') return cell.toLocaleString(locale());
  if (typeof cell === 'boolean') return t(cell ? 'dashboard.yes' : 'dashboard.no');
  return cell ?? '—';
}

export function RecordTable({ label, table }: { label: string; table: TableCard }) {
  if (table.rows.length === 0) return <Empty text={table.empty} />;
  return (
    <div className="mt-3 overflow-x-auto">
      <table aria-label={label} className="w-full text-start text-sm">
        <thead className="border-b border-slate-200 bg-slate-50 text-xs text-slate-600">
          <tr>{table.headers.map((header, i) => <th key={i} scope="col" className="px-2 py-2 font-medium">{header}</th>)}</tr>
        </thead>
        <tbody className="divide-y divide-slate-100">
          {table.rows.map(({ cells, record }, index) => (
            <tr key={index} className={`relative ${record === null ? '' : 'hover:bg-slate-50 focus-within:bg-slate-50'}`}>
              {cells.map((cell, i) => (
                <td key={i} className={`px-2 wrap-anywhere ${spacing[table.density]}`}>
                  {i === 0 && table.resource && record !== null ? (
                    <RecordLink resource={table.resource} id={record}>
                      {cell === '' || cell === null ? `#${shortId(record)}` : cellText(cell)}
                    </RecordLink>
                  ) : cellText(cell)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function RecordList({ label, list, resources }: { label: string; list: ListCard; resources: Resource[] }) {
  const resource = resources.find((r) => r.name === list.resource);
  if (!resource || list.rows.length === 0) return <Empty text={list.empty} />;
  const fields = list.fields.flatMap((key) => resource.fields.find((f) => f.key === key) ?? []);
  return (
    <ul aria-label={label} className="mt-3 divide-y divide-slate-100">
      {list.rows.map((row) => {
        const [primary, ...rest] = fields.filter((field) => !row._hidden?.includes(field.key));
        return (
          <li
            key={row.id}
            className={`relative flex flex-wrap items-center gap-x-3 gap-y-1 px-2 pe-9 text-sm hover:bg-slate-50 focus-within:bg-slate-50 ${spacing[list.density]}`}
          >
            <div className="min-w-0 flex-1 basis-24 font-medium wrap-anywhere [&_a]:relative [&_a]:z-10 [&_button]:relative [&_button]:z-10">
              {primary ? <Value field={primary} row={row} recordUrl={endpoint(resource, row.id)} /> : `#${shortId(row.id)}`}
            </div>
            {rest.map((field) => (
              <div key={field.key} className="min-w-0 text-slate-600 wrap-anywhere [&_a]:relative [&_a]:z-10 [&_button]:relative [&_button]:z-10">
                <span className="sr-only">{field.label} </span>
                <Value field={field} row={row} recordUrl={endpoint(resource, row.id)} />
              </div>
            ))}
            <RecordLink resource={row._record_resource ?? resource.name} id={row.id} />
          </li>
        );
      })}
    </ul>
  );
}
