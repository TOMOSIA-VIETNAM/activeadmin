import { apiPath } from '../lib/panelPath';
import { useEffect, useState } from 'react';
import { ApiError, request } from '../api/api';
import { href } from '../app/route';
import Crumbs from '../components/Crumbs';
import PageTitle from '../components/PageTitle';
import { t } from '../lib/i18n';
import ErrorPage, { NotFoundPage } from './ErrorPage';

export type Configuration = {
  version: string;
  resources: { key: string; label: string }[];
  storage: 'default' | 'local' | 'external';
  history: boolean;
  warnings: string[];
  security: { explicit_authorization: boolean; panel_csp: boolean; public_pictures: boolean };
  diagnostics?: { environment: string; database: string };
};

export default function StatusPage({ onError }: { onError: (error: unknown) => void }) {
  const [snapshot, setSnapshot] = useState<Configuration>();
  const [error, setError] = useState<Error>();

  useEffect(() => {
    let active = true;
    request<Configuration>(apiPath('status'))
      .then((data) => { if (active) setSnapshot(data); })
      .catch((error: Error) => {
        if (!active) return;
        if (error instanceof ApiError && error.status === 401) onError(error);
        else setError(error);
      });
    return () => { active = false; };
  }, []);

  if (error instanceof ApiError && error.status === 404) return <NotFoundPage />;
  if (error) return (
    <ErrorPage title={t('errors.load_failed')} message={error.message}>
      <a href={href()} className="btn">{t('actions.home')}</a>
    </ErrorPage>
  );

  const title = t('configuration.title');
  return (
    <>
      <Crumbs current={title} />
      <PageTitle text={title} />
      <h1 className="mb-4 text-xl font-semibold">{title}</h1>
      {!snapshot ? <p role="status">{t('app.loading')}</p> : (
        <div className="grid items-start gap-4 lg:grid-cols-2">
          <section className="card p-4">
            <h2 className="mb-2 font-semibold">{t('configuration.runtime')}</h2>
            <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
              <dt className="text-slate-600">{t('configuration.version')}</dt><dd>{snapshot.version}</dd>
              <dt className="text-slate-600">{t('configuration.storage')}</dt><dd>{t(`configuration.storage_${snapshot.storage}`)}</dd>
              <dt className="text-slate-600">{t('configuration.history')}</dt>
              <dd>{t(snapshot.history ? 'configuration.configured' : 'configuration.unconfigured')}</dd>
              {snapshot.diagnostics && (
                <>
                  <dt className="text-slate-600">{t('configuration.environment')}</dt><dd>{snapshot.diagnostics.environment}</dd>
                  <dt className="text-slate-600">{t('configuration.database_backend')}</dt><dd>{snapshot.diagnostics.database}</dd>
                </>
              )}
            </dl>
          </section>
          <section className="card p-4">
            <h2 className="mb-2 font-semibold">{t('configuration.resources')}</h2>
            {snapshot.resources.length ? (
              <ul className="columns-2 gap-4 text-sm">
                {snapshot.resources.map(({key, label}) => (
                  <li key={key} className="break-inside-avoid pb-1"><a className="text-brand-700 hover:underline" href={href(key)}>{label}</a></li>
                ))}
              </ul>
            ) : <p className="text-sm text-slate-600">{t('app.no_resources')}</p>}
          </section>
          <section className="card p-4 lg:col-span-2">
            <h2 className="mb-2 font-semibold">{t('configuration.security.title')}</h2>
            <dl className="grid grid-cols-[1fr_1fr] gap-x-4 gap-y-2 text-sm">
              <dt className="text-slate-600">{t('configuration.security.explicit_authorization')}</dt>
              <dd>{t(snapshot.security.explicit_authorization ? 'configuration.configured' : 'configuration.unconfigured')}</dd>
              <dt className="text-slate-600">{t('configuration.security.panel_csp')}</dt>
              <dd>{t(snapshot.security.panel_csp ? 'configuration.configured' : 'configuration.unconfigured')}</dd>
              <dt className="text-slate-600">{t('configuration.security.public_pictures')}</dt>
              <dd>{t(snapshot.security.public_pictures ? 'configuration.security.pictures_public' : 'configuration.security.no_visible_picture_fields')}</dd>
            </dl>
            <h3 className="mb-1 mt-4 text-sm font-semibold">{t('configuration.security.verify_before_deployment')}</h3>
            <ul className="list-disc space-y-1 ps-5 text-sm">
              <li>{t('configuration.security.check_access')}</li>
              <li>{t('configuration.security.check_storage')}</li>
              <li>{t('configuration.security.check_https')}</li>
            </ul>
          </section>
          {!!snapshot.warnings.length && (
            <section className="rounded-md border border-amber-200 bg-amber-50 p-4 text-amber-900 lg:col-span-2">
              <h2 className="mb-2 font-semibold">{t('configuration.warnings')}</h2>
              <ul className="list-disc space-y-1 ps-5 text-sm">
                {snapshot.warnings.map((warning, index) => <li key={index}>{warning}</li>)}
              </ul>
            </section>
          )}
        </div>
      )}
    </>
  );
}
