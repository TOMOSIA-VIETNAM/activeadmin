import { type Resource } from '../../api/api';
import { go, href } from '../../app/route';
import PageTitle from '../../components/PageTitle';
import { t } from '../../lib/i18n';
import { NotFoundPage } from '../../pages/ErrorPage';
import useActionFlow from './useActionFlow';
import { splitIds } from '../../lib/ids.ts';

export default function LinkedAction({ resource, actionKey, query, onError }: {
  resource: Resource;
  actionKey: string;
  query: string;
  onError: (error: unknown) => void;
}) {
  const action = resource.actions.find(candidate => candidate.key === actionKey && !candidate.association);
  const ids = splitIds(new URLSearchParams(query).get('ids') ?? '');
  const valid = action && (action.standalone ? ids.length === 0 : ids.length > 0);
  const back = href(resource.name);
  const { form, running, choose } = useActionFlow(onError, notice => go(back, notice), undefined,
    valid ? { action, resource, ids, count: ids.length, confirm: true } : undefined);
  if (!valid) return <NotFoundPage />;
  return <>
    <PageTitle text={action.label} />
    <h1 className="mb-3 text-xl font-semibold">{action.label}</h1>
    <div className="flex gap-2">
      <a href={back} className="btn">{t('actions.back')}</a>
      <button className="btn" type="button" disabled={running}
        onClick={() => choose({ action, resource, ids, count: ids.length, confirm: true })}>{action.label}</button>
    </div>
    {form}
  </>;
}
