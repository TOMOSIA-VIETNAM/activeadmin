import { apiPath } from '../../lib/panelPath';
import { useEffect, useMemo, useState } from 'react';
import { href } from '../../app/route';
import { type Id, request, type Resource, shortId } from '../../api/api';
import PageTitle from '../../components/PageTitle';
import Skeleton from '../../components/Skeleton';
import { moment } from '../../fields';
import { t } from '../../lib/i18n';
import { ChangeLines, type Entry, Undo, useNames } from './History';
import { segment } from '../../lib/ids.ts';

type Logged = Entry & { user_pid: string; resource: string; record: Id; exists: boolean };
export type Page = { entries: Logged[]; next: Id | null; resources: { name: string; label: string }[] };

const FILTERS = ['user', 'resource', 'action', 'from', 'to'] as const;
type Filters = Record<(typeof FILTERS)[number], string>;

const EVENTS = ['create', 'update', 'delete', 'restore', 'force_delete', 'revert'];

const fromAddress = (): Filters => {
  const query = new URLSearchParams(location.search);
  return Object.fromEntries(FILTERS.map((key) => [key, query.get(key) ?? ''])) as Filters;
};

const queryOf = (filters: Filters) =>
  new URLSearchParams(FILTERS.flatMap((key) => (filters[key] ? [[key, filters[key]]] : []))).toString();

function Line({ entry, resource, onPerson, onUndone, onError }: {
  entry: Logged;
  resource: Resource | undefined;
  onPerson: (pid: string) => void;
  onUndone: () => void;
  onError: (e: unknown) => void;
}) {
  const only = useMemo(() => [entry], [entry]);
  const named = useNames(resource ?? ({ fields: [] } as unknown as Resource), only);
  const record = `${resource?.label ?? entry.resource} #${shortId(entry.record)}`;
  return (
    <li className="px-4 py-2">
      <div className="flex flex-wrap justify-between gap-2">
        <span className="min-w-0 break-words">
          {entry.user_pid ? (
            <button type="button" className="cursor-pointer font-medium hover:underline" onClick={() => onPerson(entry.user_pid)}>
              {entry.user}
            </button>
          ) : (
            <span className="font-medium">—</span>
          )}{' '}
          {t(`history.${entry.action}`, { action: entry.label ?? '' })}{' · '}
          {entry.exists ? (
            <a className="text-brand-700 hover:underline" href={href(`${entry.resource}/${segment(entry.record)}`)}>{record}</a>
          ) : (
            <span className="text-slate-500">{record} ({t('audit.gone')})</span>
          )}
        </span>
        <time className="text-slate-500">{moment(entry.at)}</time>
      </div>
      {resource && <ChangeLines resource={resource} record={{}} entry={entry} named={named} />}
      {entry.revertible && resource && <Undo resource={resource} id={entry.record} event={entry.id} onDone={onUndone} onError={onError} />}
    </li>
  );
}

/** Everything in the history the user may see, newest first. */
export default function AuditLog({ resources, onError }: { resources: Resource[]; onError: (e: unknown) => void }) {
  const [filters, setFilters] = useState(fromAddress);
  const [typed, setTyped] = useState(filters);
  const [page, setPage] = useState<Page>();
  const [entries, setEntries] = useState<Logged[]>([]);
  const [loading, setLoading] = useState(true);
  // Which events to read on from, and a count to read again.
  const [before, setBefore] = useState<Id>();
  const [round, setRound] = useState(0);

  useEffect(() => {
    let current = true;
    const query = new URLSearchParams(queryOf(filters));
    if (before !== undefined) query.set('before', String(before));
    setLoading(true);
    request<Page>(apiPath(`history?${query}`))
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
  }, [filters, before, round]);

  const show = (next: Filters) => {
    const query = queryOf(next);
    history.replaceState(history.state, '', query ? `${location.pathname}?${query}` : location.pathname);
    setTyped(next);
    setBefore(undefined);
    setFilters(next);
  };
  const reload = () => {
    setBefore(undefined);
    setRound((n) => n + 1);
  };
  const set = (key: keyof Filters) => (e: { target: { value: string } }) => setTyped({ ...typed, [key]: e.target.value });
  const label = 'flex min-w-0 flex-col gap-1 text-xs text-slate-500';

  return (
    <>
      <PageTitle text={t('audit.title')} />
      <h1 className="mb-3 text-xl font-semibold">{t('audit.title')}</h1>
      <form
        className="mb-3 flex flex-wrap items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          show(typed);
        }}
      >
        <label className={label}>
          {t('audit.person')}
          <input className="input w-44" value={typed.user} onChange={set('user')} />
        </label>
        <label className={label}>
          {t('audit.resource')}
          <select className="input w-auto" value={typed.resource} onChange={set('resource')}>
            <option value="">{t('audit.any')}</option>
            {page?.resources.map((r) => <option key={r.name} value={r.name}>{r.label}</option>)}
          </select>
        </label>
        <label className={label}>
          {t('audit.event')}
          <select className="input w-auto" value={typed.action} onChange={set('action')}>
            <option value="">{t('audit.any')}</option>
            {EVENTS.map((event) => <option key={event} value={event}>{t(`audit.events.${event}`)}</option>)}
          </select>
        </label>
        <label className={label}>
          {t('audit.from')}
          <input className="input w-auto" type="date" value={typed.from} onChange={set('from')} />
        </label>
        <label className={label}>
          {t('audit.to')}
          <input className="input w-auto" type="date" value={typed.to} onChange={set('to')} />
        </label>
        <button type="submit" className="btn">{t('audit.apply')}</button>
        {queryOf(filters) && (
          <button type="button" className="btn" onClick={() => show({ user: '', resource: '', action: '', from: '', to: '' })}>
            {t('audit.clear')}
          </button>
        )}
      </form>
      {!page && loading && <div className="card p-4"><Skeleton lines={6} /></div>}
      {page && (
        <ol className="card divide-y divide-slate-100 text-sm" aria-busy={loading}>
          {entries.length === 0 && !loading && <li className="px-4 py-2 text-slate-500">{t('audit.empty')}</li>}
          {entries.map((entry) => (
            <Line
              key={entry.id}
              entry={entry}
              resource={resources.find((r) => r.name === entry.resource)}
              onPerson={(pid) => show({ ...filters, user: pid })}
              onUndone={reload}
              onError={onError}
            />
          ))}
        </ol>
      )}
      {page?.next != null && (
        <button type="button" className="btn mt-3" disabled={loading} onClick={() => setBefore(page.next!)}>
          {t('audit.more')}
        </button>
      )}
    </>
  );
}
