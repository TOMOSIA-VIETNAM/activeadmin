import { useEffect, useState } from 'react';
import { ApiError, request, type Choice } from '../../api/api';
import Dialog from '../../components/Dialog';
import { t } from '../../lib/i18n';

type Props = {
  url: string;
  resource: string;
  onDone: () => void;
  onClose: () => void;
  onError: (error: unknown) => void;
};

export type Offered = { choices: Choice[]; more: boolean };

const PAGE = 50;
const MOST = 500;

/** Picks existing records to attach, as many as wanted, in one go. */
export default function AttachDialog({ url, resource, onDone, onClose, onError }: Props) {
  const [text, setText] = useState('');
  const [limit, setLimit] = useState(PAGE);
  const [offered, setOffered] = useState<Offered | null>(null);
  const [picked, setPicked] = useState<Map<string, string>>(new Map());
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const failed = (error: unknown) => {
    if (error instanceof ApiError) setError(error.message);
    else onError(error);
  };
  // A new search starts again from the first page.
  useEffect(() => setLimit(PAGE), [text]);
  useEffect(() => {
    let current = true;
    const wait = setTimeout(() => {
      const query = new URLSearchParams({ q: text.trim(), limit: String(limit) });
      request<Offered>(`${url}/options?${query}`).then((found) => current && setOffered(found), failed);
    }, 250);
    return () => {
      current = false;
      clearTimeout(wait);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [url, text, limit]);
  const toggle = (choice: Choice) => {
    const id = String(choice.id);
    const next = new Map(picked);
    if (next.has(id)) next.delete(id);
    else next.set(id, String(choice.label ?? id));
    setPicked(next);
  };
  const attach = () => {
    if (!picked.size || saving) return;
    setSaving(true);
    setError('');
    request(`${url}/members`, 'POST', { ids: [...picked.keys()] })
      .then(onDone, failed)
      .finally(() => setSaving(false));
  };
  const full = picked.size >= MOST;
  return (
    <Dialog title={t('related_panel.attach_title', { resource })}
      submit={t('related_panel.attach_count', { count: picked.size })}
      submitDisabled={!picked.size || saving} preventCancel={saving}
      onSubmit={attach} onCancel={() => { if (!saving) onClose(); }}>
      <p>{t('related_panel.attach_help')}</p>
      <input type="search" className="input" value={text} onChange={(e) => setText(e.target.value)}
        aria-label={t('related_panel.find_record')} placeholder={t('related_panel.find_record')} />
      <ul className="mt-2 max-h-64 overflow-y-auto" aria-busy={!offered}>
        {offered?.choices.map((choice) => {
          const id = String(choice.id);
          return (
            <li key={id}>
              <label className="flex items-center gap-2 py-1">
                <input type="checkbox" checked={picked.has(id)} disabled={full && !picked.has(id)}
                  onChange={() => toggle(choice)} />
                <span>{String(choice.label ?? id)}</span>
              </label>
            </li>
          );
        })}
      </ul>
      {offered && !offered.choices.length && <p className="text-sm">{t('related_panel.nothing_to_attach')}</p>}
      {offered?.more && limit < MOST && (
        <button type="button" className="btn mt-2" onClick={() => setLimit(limit + PAGE)}>
          {t('related_panel.load_more')}
        </button>
      )}
      {error && <p role="alert" className="text-sm text-red-700">{error}</p>}
    </Dialog>
  );
}
