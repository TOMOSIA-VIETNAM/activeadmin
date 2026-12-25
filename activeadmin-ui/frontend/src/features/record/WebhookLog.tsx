import { useEffect, useState } from 'react';
import { href } from '../../app/route';
import { type Id, request, type Resource, shortId } from '../../api/api';
import PageTitle from '../../components/PageTitle';
import Skeleton from '../../components/Skeleton';
import { moment } from '../../fields';
import { t } from '../../lib/i18n';
import { apiPath } from '../../lib/panelPath';
import { segment } from '../../lib/ids.ts';

type Attempt = {
  id: number;
  delivery: string;
  url: string;
  event: string;
  resource: string;
  record: Id;
  exists: boolean;
  attempt: number;
  status: number | null;
  delivered: boolean;
  response: string | null;
  at: string;
};
type Page = { entries: Attempt[]; next: number | null };

function Line({ entry, resource }: { entry: Attempt; resource: Resource | undefined }) {
  const record = `${resource?.label ?? entry.resource} #${shortId(entry.record)}`;
  return (
    <li className="px-4 py-2">
      <div className="flex flex-wrap justify-between gap-2">
        <span className="min-w-0 break-all">
          <span className={entry.delivered ? 'font-medium text-emerald-700' : 'font-medium text-red-700'}>
            {entry.delivered ? t('webhooks.delivered') : t('webhooks.failed')}
            {entry.status !== null && ` (${entry.status})`}
          </span>{' · '}
          {entry.event}{' · '}
          {entry.exists ? (
            <a className="text-brand-700 hover:underline" href={href(`${entry.resource}/${segment(entry.record)}`)}>{record}</a>
          ) : (
            <span className="text-slate-500">{record} ({t('audit.gone')})</span>
          )}
        </span>
        <time className="text-slate-500">{moment(entry.at)}</time>
      </div>
      <div className="break-all text-slate-500">
        {entry.url} · {t('webhooks.attempt', { number: String(entry.attempt) })} · <code>{entry.delivery}</code>
      </div>
      {entry.response && (
        <details>
          <summary className="cursor-pointer text-slate-500">{t('webhooks.response')}</summary>
          <pre className="mt-1 max-h-60 overflow-auto rounded bg-slate-50 p-2 text-xs break-all whitespace-pre-wrap">{entry.response}</pre>
        </details>
      )}
    </li>
  );
}

/** The attempts to deliver webhooks, newest first. */
export default function WebhookLog({ resources, onError }: { resources: Resource[]; onError: (e: unknown) => void }) {
  const [page, setPage] = useState<Page>();
  const [entries, setEntries] = useState<Attempt[]>([]);
  const [loading, setLoading] = useState(true);
  const [before, setBefore] = useState<number>();

  useEffect(() => {
    let current = true;
    setLoading(true);
    request<Page>(apiPath(`webhook-deliveries${before === undefined ? '' : `?before=${before}`}`))
      .then((found) => {
        if (!current) return;
        setPage(found);
        setEntries((shown) => (before === undefined ? found.entries : [...shown, ...found.entries]));
      })
      .catch((e) => current && onError(e))
      .finally(() => current && setLoading(false));
    return () => {
      current = false;
    };
  }, [before]);

  return (
    <>
      <PageTitle text={t('webhooks.title')} />
      <h1 className="mb-3 text-xl font-semibold">{t('webhooks.title')}</h1>
      {!page && loading && <div className="card p-4"><Skeleton lines={6} /></div>}
      {page && (
        <ol className="card divide-y divide-slate-100 text-sm" aria-busy={loading}>
          {entries.length === 0 && !loading && <li className="px-4 py-2 text-slate-500">{t('webhooks.empty')}</li>}
          {entries.map((entry) => (
            <Line key={entry.id} entry={entry} resource={resources.find((r) => r.name === entry.resource)} />
          ))}
        </ol>
      )}
      {page?.next != null && (
        <button type="button" className="btn mt-3" disabled={loading} onClick={() => setBefore(page.next!)}>
          {t('webhooks.more')}
        </button>
      )}
    </>
  );
}
