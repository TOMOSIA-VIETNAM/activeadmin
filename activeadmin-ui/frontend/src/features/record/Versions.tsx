import { useEffect, useState } from 'react';
import { endpoint, request, type Resource, type Row } from '../../api/api';
import { moment } from '../../fields';
import useConfirm from '../../components/useConfirm';
import { t } from '../../lib/i18n';
import { ChangeLines, type Entry, useNames } from './History';

export type Version = { id: number; user: string | null; at: string };

type Props = {
  resource: Resource;
  record: Row;
  id: string;
  /** Changes when the record does, to load the versions again. */
  version: unknown;
  canRestore: boolean;
  onRestored: () => void;
  onError: (e: unknown) => void;
};

const CURRENT = 'current';

/** The versions kept of a record: compare any two, or go back to one. */
export default function Versions({ resource, record, id, version, canRestore, onRestored, onError }: Props) {
  const [versions, setVersions] = useState<Version[]>();
  const [from, setFrom] = useState<number>();
  const [to, setTo] = useState<number | typeof CURRENT>(CURRENT);
  const [diff, setDiff] = useState<Pick<Entry, 'changes'>>();
  const [restoring, setRestoring] = useState(false);
  const { dialog, ask } = useConfirm();
  const named = useNames(resource, diff ? [diff as Entry] : undefined);

  useEffect(() => {
    request<Version[]>(`${endpoint(resource, id)}/versions`)
      .then((found) => {
        setVersions(found);
        // Compare the one before the last save with it, to start with.
        setFrom((chosen) => (chosen !== undefined && found.some((v) => v.id === chosen) ? chosen : (found[1] ?? found[0])?.id));
        setTo((chosen) => (chosen === CURRENT || found.some((v) => v.id === chosen) ? chosen : CURRENT));
      })
      .catch(onError);
  }, [version]);

  useEffect(() => {
    if (from === undefined) return setDiff(undefined);
    const against = to === CURRENT ? '' : `&to=${to}`;
    // An answer to an earlier choice may arrive after a later one.
    let stale = false;
    request<Pick<Entry, 'changes'>>(`${endpoint(resource, id)}/versions/compare?from=${from}${against}`)
      .then((next) => { if (!stale) setDiff(next); })
      .catch((error) => { if (!stale) onError(error); });
    return () => { stale = true; };
  }, [from, to, version]);

  if (!versions || versions.length === 0) return null;
  const label = (v: Version) => `${moment(v.at)} · ${v.user ?? '—'}`;
  const restore = () => {
    const chosen = versions.find((v) => v.id === from);
    if (!chosen) return;
    ask({
      label: t('versions.restore'),
      text: t('versions.confirm_restore', { at: moment(chosen.at) }),
      onYes: () => {
        setRestoring(true);
        request(`${endpoint(resource, id)}/versions/${chosen.id}/restore`, 'POST')
          .then(onRestored)
          .catch(onError)
          .finally(() => setRestoring(false));
      },
    });
  };

  const empty = diff && Object.keys(diff.changes).length === 0;
  return (
    <section className="mt-5">
      {dialog}
      <h2 className="mb-1.5 text-base font-semibold">{t('versions.title')}</h2>
      <div className="card space-y-3 px-4 py-3 text-sm">
        <div className="flex flex-wrap items-center gap-2">
          <label className="flex items-center gap-1.5">
            {t('versions.compare')}
            <select className="input w-auto" value={from} onChange={(e) => setFrom(Number(e.target.value))}>
              {versions.map((v) => (
                <option key={v.id} value={v.id}>
                  {label(v)}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-1.5">
            {t('versions.with')}
            <select className="input w-auto" value={to} onChange={(e) => setTo(e.target.value === CURRENT ? CURRENT : Number(e.target.value))}>
              <option value={CURRENT}>{t('versions.current')}</option>
              {versions.map((v) => (
                <option key={v.id} value={v.id}>
                  {label(v)}
                </option>
              ))}
            </select>
          </label>
          {canRestore && (
            <button type="button" className="btn ms-auto" disabled={restoring || from === undefined} onClick={restore}>
              {t('versions.restore')}
            </button>
          )}
        </div>
        {empty && <p className="text-slate-500">{t('versions.same')}</p>}
        {diff && !empty && <ChangeLines resource={resource} record={record} entry={diff} named={named} />}
      </div>
    </section>
  );
}
