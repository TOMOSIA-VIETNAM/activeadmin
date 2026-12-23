import { useEffect, useState } from 'react';
import { href } from '../../app/route';
import { ApiError, endpoint, request, type Resource } from '../../api/api';
import ErrorPage, { LoadFailed } from '../../pages/ErrorPage';
import { t } from '../../lib/i18n';
import Form from './Form';
import Show from './Show';
import RecordTabs from '../developer/RecordTabs';

type Props = {
  resource: Resource;
  resources: Resource[];
  query: string;
  onError: (e: unknown) => void;
};

/**
 * The one record of a resource that has only one: on its form, or as it is if
 * it can't be changed; and a form for it if it hasn't been saved yet.
 */
export default function Single(props: Props) {
  const { resource, onError } = props;
  // `null`: not saved yet.
  const [id, setId] = useState<string | null>();
  const [failed, setFailed] = useState<Error>();

  const load = () => {
    setFailed(undefined);
    request<{ id: string | number | null }>(`${endpoint(resource)}/single`)
      .then((found) => setId(found.id === null ? null : String(found.id)))
      .catch((e: Error) => (e instanceof ApiError && e.status === 401 ? onError(e) : setFailed(e)));
  };
  useEffect(load, []);

  if (failed) return <LoadFailed error={failed} list={href()} onRetry={load} />;
  if (id === undefined) return <p className="p-6 text-slate-500">{t('app.loading')}</p>;
  if (id !== null && !resource.can.update) return <Show {...props} id={id} />;
  if (id === null && !resource.can.create) {
    return <ErrorPage title={t('errors.not_allowed')}><></></ErrorPage>;
  }
  return (
    <RecordTabs url={resource.raw && id !== null ? endpoint(resource, id) : undefined} onError={onError}>
      <Form {...props} id={id ?? undefined} start={new URLSearchParams()} />
    </RecordTabs>
  );
}
