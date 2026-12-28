import PageTitle from '../components/PageTitle';
import Crumbs from '../components/Crumbs';
import type { ReactNode } from 'react';
import { ApiError } from '../api/api';
import { t } from '../lib/i18n';
import { href } from '../app/route';

type Props = {
  title: string;
  message?: string;
  /** Where to go from here. */
  children: ReactNode;
};

/** A page in place of one that can't be shown. */
export default function ErrorPage({ title, message, children }: Props) {
  return (
    <>
      <Crumbs current={title} />
      <div className="card px-6 py-16 text-center">
        <PageTitle text={title} />
        <h1 className="text-2xl font-bold tracking-tight text-slate-900">{title}</h1>
        {message && <p className="mt-2 text-slate-500">{message}</p>}
        <div className="mt-6 flex flex-wrap justify-center gap-2">{children}</div>
      </div>
    </>
  );
}

/** For an address with no page behind it. */
export const NotFoundPage = () => (
  <ErrorPage title={t('errors.not_found')} message={t('errors.not_found_hint')}>
    <a href={href()} className="btn-primary">{t('actions.home')}</a>
  </ErrorPage>
);

/** For a record that couldn't be loaded, whatever the reason. */
export function LoadFailed({ error, list, onRetry }: { error: Error; list: string; onRetry: () => void }) {
  const status = error instanceof ApiError ? error.status : 0;
  const back = <a href={list} className="btn">{t('actions.to_list')}</a>;
  if (status === 404) {
    return (
      <ErrorPage title={t('errors.not_found')} message={t('errors.not_found_hint')}>
        {back}
      </ErrorPage>
    );
  }
  if (status === 403) return <ErrorPage title={error.message}>{back}</ErrorPage>;
  return (
    <ErrorPage title={t('errors.load_failed')} message={error.message}>
      {back}
      <button type="button" className="btn-primary" onClick={onRetry}>{t('actions.retry')}</button>
    </ErrorPage>
  );
}
