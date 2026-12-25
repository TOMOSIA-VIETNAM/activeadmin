import { type ReactNode, useEffect, useState } from 'react';
import { href } from '../../app/route';
import Crumbs from '../../components/Crumbs';
import PageTitle from '../../components/PageTitle';
import { t } from '../../lib/i18n';
import { apiPath } from '../../lib/panelPath';
import { LoadFailed } from '../../pages/ErrorPage';
import { type ReferenceField, type ReferenceResource, search, type Target } from './searchReference';
import { useLoaded } from './useLoaded';

const badge = 'rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700';
const anchor = (key: string) => `reference-${key}`;

export default function Reference({ onError }: { onError: (error: unknown) => void }) {
  const { data, error } = useLoaded<{ resources: ReferenceResource[] }>(apiPath('developer/reference'), onError);
  const [query, setQuery] = useState('');
  // The resource a link asked for, shown once the search no longer hides it.
  const [wanted, setWanted] = useState<string>();
  useEffect(() => {
    if (!wanted) return;
    const heading = document.getElementById(anchor(wanted));
    heading?.scrollIntoView({ block: 'start' });
    heading?.focus({ preventScroll: true });
    setWanted(undefined);
  }, [wanted]);

  const title = t('developer.reference');
  if (error) return <LoadFailed error={error} list={href()} onRetry={() => location.reload()} />;

  const resources = search(data?.resources ?? [], query);
  const jump = (target: Target) => (
    <button type="button" className="cursor-pointer text-start text-brand-700 hover:underline" onClick={() => {
      setQuery('');
      setWanted(target.resource);
    }}>
      {target.label}
    </button>
  );
  return (
    <>
      <Crumbs current={title} />
      <PageTitle text={title} />
      <h1 className="mb-2 text-xl font-semibold">{title}</h1>
      <p className="mb-3 text-sm text-slate-600">{t('developer.reference_intro')}</p>
      <input type="search" className="input mb-3 w-full max-w-md" value={query} onChange={(event) => setQuery(event.target.value)}
        aria-label={t('developer.search')} placeholder={t('developer.search')} />
      {!data ? <p role="status">{t('app.loading')}</p> : !data.resources.length ? (
        <p className="card p-4 text-sm text-slate-600">{t('app.no_resources')}</p>
      ) : !resources.length ? (
        <p role="status" className="card p-4 text-sm text-slate-600">{t('developer.no_match')}</p>
      ) : (
        <div className="space-y-4">
          <nav aria-label={t('developer.contents')} className="card p-4">
            <ul className="flex flex-wrap gap-x-4 gap-y-1 text-sm">
              {resources.map((resource) => <li key={resource.key}>{jump({ resource: resource.key, label: resource.label })}</li>)}
            </ul>
          </nav>
          {resources.map((resource) => <Entry key={resource.key} resource={resource} jump={jump} />)}
        </div>
      )}
    </>
  );
}

function Entry({ resource, jump }: { resource: ReferenceResource; jump: (target: Target) => ReactNode }) {
  return (
    <section className="card p-4 text-sm" aria-labelledby={anchor(resource.key)}>
      <h2 id={anchor(resource.key)} tabIndex={-1} className="text-base font-semibold wrap-anywhere">
        <a className="text-brand-700 hover:underline" href={href(resource.key)}>{resource.label}</a>{' '}
        <code className="text-xs font-normal text-slate-600">{resource.key}</code>
      </h2>
      {resource.description && <p className="mt-1 wrap-anywhere text-slate-600">{resource.description}</p>}
      <p className="mt-2 flex flex-wrap gap-2">
        <span className={badge}>
          {resource.table ? <>{t('developer.table')}: <code>{resource.table}</code></> : t('developer.custom_source')}
        </span>
        {resource.singleton && <span className={badge}>{t('developer.singleton')}</span>}
        {resource.discriminator && <span className={badge}>{t('developer.discriminator', resource.discriminator)}</span>}
        {resource.group && <span className={badge}>{t('developer.menu_group')}: {resource.group}</span>}
        {resource.cluster && <span className={badge}>{t('developer.cluster')}: {resource.cluster}</span>}
      </p>
      <Part title={t('developer.fields')} items={resource.fields}>
        {(field) => <FieldEntry field={field} jump={jump} />}
      </Part>
      <Part title={t('developer.actions')} items={resource.actions}>
        {(action) => (
          <p className="flex flex-wrap items-center gap-2">
            <span>{action.label}</span>
            <code className="text-xs text-slate-600">{action.key}</code>
            <span className={badge}>{t(`developer.requires_${action.requires}`)}</span>
            {action.destructive && <span className={badge}>{t('developer.destructive')}</span>}
            {action.standalone && <span className={badge}>{t('developer.standalone')}</span>}
          </p>
        )}
      </Part>
      <Part title={t('developer.filters')} items={resource.filters}>
        {(filter) => <p>{filter.label} <code className="text-xs text-slate-600">{filter.key}</code></p>}
      </Part>
      <Part title={t('developer.scopes')} items={resource.scopes}>
        {(scope) => <p>{scope.label} <code className="text-xs text-slate-600">{scope.key}</code></p>}
      </Part>
      <Part title={t('developer.related')} items={resource.related.map((related) => ({ ...related, key: `${related.kind}.${related.resource}.${related.key}`, to: related }))}>
        {(related) => <p>{jump(related.to)} <code className="text-xs wrap-anywhere text-slate-600">{related.to.kind} · {related.to.key}</code></p>}
      </Part>
    </section>
  );
}

function Part<T extends { key: string }>({ title, items, children }: { title: string; items: T[]; children: (item: T) => ReactNode }) {
  if (!items.length) return null;
  return (
    <>
      <h3 className="mt-4 mb-1 font-semibold">{title}</h3>
      <ul className="divide-y divide-slate-200">
        {items.map((item) => <li key={item.key} className="py-2 wrap-anywhere">{children(item)}</li>)}
      </ul>
    </>
  );
}

function FieldEntry({ field, jump }: { field: ReferenceField; jump: (target: Target) => ReactNode }) {
  const traits = (['required', 'readonly', 'sortable', 'searchable', 'filterable'] as const).filter((name) => field[name]);
  return (
    <div className="space-y-1">
      <p className="flex flex-wrap items-center gap-2">
        <span className="font-medium">{field.label}</span>
        <code className="text-xs text-slate-600">{field.key}</code>
        <code className="text-xs text-slate-600">{field.kind}</code>
        {traits.map((name) => <span key={name} className={badge}>{t(`developer.${name}`)}</span>)}
      </p>
      {field.columns.length > 0 && (
        <p className="text-slate-600">{t('developer.column')}: <code className="text-xs">{field.columns.join(', ')}</code></p>
      )}
      {field.views.length > 0 && (
        <p className="text-slate-600">{t('developer.pages')}: {field.views.map((view) => t(`developer.view_${view}`)).join(', ')}</p>
      )}
      {field.targets.length > 0 && (
        <p className="flex flex-wrap gap-2 text-slate-600">
          {t('developer.related')}:{field.targets.map((target) => <span key={target.resource}>{jump(target)}</span>)}
        </p>
      )}
    </div>
  );
}
