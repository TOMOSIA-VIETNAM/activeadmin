import { useState } from 'react';
import { href } from '../../app/route';
import Crumbs from '../../components/Crumbs';
import PageTitle from '../../components/PageTitle';
import { t } from '../../lib/i18n';
import { apiPath } from '../../lib/panelPath';
import { LoadFailed } from '../../pages/ErrorPage';
import CopyButton from './CopyButton';
import { useLoaded } from './useLoaded';

type Column = {
  name: string;
  type: string;
  nullable: boolean;
  covered: boolean;
  fields: { resource: string; key: string; label: string }[];
  managed: 'id' | 'resource' | 'timestamp' | null;
  masked: boolean;
  line?: string;
  note?: 'secret' | 'unsupported';
};
type Table = { key: string; table: string | null; resources: { key: string; label: string }[]; columns: Column[] };

const badge = 'rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700';

export default function Columns({ onError }: { onError: (error: unknown) => void }) {
  const { data, error } = useLoaded<{ tables: Table[] }>(apiPath('developer/columns'), onError);
  const [all, setAll] = useState(false);
  const title = t('developer.columns');
  if (error) return <LoadFailed error={error} list={href()} onRetry={() => location.reload()} />;

  const tables = (data?.tables ?? []).flatMap((table) => {
    const columns = table.columns.filter((column) => all || (!column.covered && !column.managed));
    return columns.length ? [{ ...table, columns }] : [];
  });
  return (
    <>
      <Crumbs current={title} />
      <PageTitle text={title} />
      <h1 className="mb-2 text-xl font-semibold">{title}</h1>
      <p className="mb-3 text-sm text-slate-600">{t('developer.columns_intro')}</p>
      <label className="mb-4 flex w-fit items-center gap-2 text-sm">
        <input type="checkbox" checked={all} onChange={(event) => setAll(event.target.checked)} />
        {t('developer.show_declared')}
      </label>
      {!data ? <p role="status">{t('app.loading')}</p> : !tables.length ? (
        <p className="card p-4 text-sm text-slate-600">{t(data.tables.length ? 'developer.all_declared' : 'app.no_resources')}</p>
      ) : (
        <div className="space-y-4">
          {tables.map((table) => (
            <section key={table.key} className="card p-4" aria-labelledby={`columns-${table.key}`}>
              <h2 id={`columns-${table.key}`} className="font-semibold wrap-anywhere">
                {table.resources.map((resource, index) => (
                  <span key={resource.key}>
                    {index > 0 && ', '}
                    <a className="text-brand-700 hover:underline" href={href(resource.key)}>{resource.label}</a>
                  </span>
                ))}
              </h2>
              <p className="mb-2 text-sm text-slate-600">
                {table.table ? <>{t('developer.table')}: <code className="wrap-anywhere">{table.table}</code></> : t('developer.custom_source')}
              </p>
              <ul className="divide-y divide-slate-200">
                {table.columns.map((column) => (
                  <li key={column.name} className="space-y-1.5 py-3 text-sm">
                    <p className="flex flex-wrap items-center gap-2">
                      <code className="font-semibold wrap-anywhere">{column.name}</code>
                      <span className={badge}>{t('developer.type')}: {column.type}</span>
                      {column.nullable && <span className={badge}>{t('developer.nullable')}</span>}
                      {column.masked && <span className={badge}>{t('developer.masked_badge')}</span>}
                    </p>
                    {column.covered && (
                      <p className="wrap-anywhere text-slate-600">
                        {t('developer.declared_by')}:{' '}
                        {column.fields.length
                          ? column.fields.map((field) => `${field.label} (${field.resource}.${field.key})`).join(', ')
                          : t('developer.restricted')}
                      </p>
                    )}
                    {!column.covered && column.managed && <p className="text-slate-600">{t(`developer.managed_${column.managed}`)}</p>}
                    {column.note && <p className="text-slate-600">{t(`developer.note_${column.note}`)}</p>}
                    {column.line && (
                      <div>
                        <p className="mb-1 text-slate-600">{t('developer.add_to', { resource: table.key })}</p>
                        <div className="flex flex-wrap items-center gap-2">
                          <code dir="ltr" className="min-w-0 rounded bg-slate-50 px-2 py-1 text-xs wrap-anywhere">{column.line}</code>
                          <CopyButton text={column.line} label={t('developer.copy_code')} about={column.name} />
                        </div>
                      </div>
                    )}
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
    </>
  );
}
