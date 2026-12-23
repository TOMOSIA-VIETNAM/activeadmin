import { useEffect, useEffectEvent, useId, useState, type FormEvent } from 'react';
import { ApiError, request } from '../../api/api';
import FieldError from '../../components/FieldError';
import useConfirm from '../../components/useConfirm';
import { moment } from '../../fields';
import { t } from '../../lib/i18n';

type Comment = { id: string; user: string; body: string; at: string; removable: boolean };
export type Page = { comments: Comment[]; before: string | null; may_write: boolean };

export function useRecordComments(url: string | undefined, onError: (error: unknown) => void) {
  const [loaded, setLoaded] = useState<Page>();
  const [failed, setFailed] = useState(false);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const report = useEffectEvent(onError);
  useEffect(() => {
    if (!url) return;
    const loading = new AbortController();
    request<Page>(url, 'GET', undefined, { signal: loading.signal }).then(
      (page) => { if (!loading.signal.aborted) setLoaded(page); },
      (error: unknown) => {
        if (!loading.signal.aborted) {
          setFailed(true);
          report(error);
        }
      },
    );
    return () => loading.abort();
  }, [url]);

  const older = async () => {
    if (!url || !loaded?.before || loadingOlder) return;
    setLoadingOlder(true);
    try {
      const page = await request<Page>(`${url}?${new URLSearchParams({ before: loaded.before })}`);
      setLoaded((current) => current && ({
        ...page, comments: [...current.comments, ...page.comments],
      }));
    } catch (error) {
      onError(error);
    } finally {
      setLoadingOlder(false);
    }
  };
  const post = async (body: string) => {
    if (!url) return;
    const comment = await request<Comment>(url, 'POST', { body });
    setLoaded((current) => current && ({ ...current, comments: [comment, ...current.comments] }));
  };
  const remove = async (id: string) => {
    if (!url) return;
    await request(`${url}/${encodeURIComponent(id)}`, 'DELETE');
    setLoaded((current) => current && ({ ...current, comments: current.comments.filter((comment) => comment.id !== id) }));
  };
  return { data: url ? loaded : undefined, failed, loadingOlder, older, post, remove };
}

export function CommentForm({ onPost, onError }: {
  onPost: (body: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const id = useId();
  const [body, setBody] = useState('');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError(undefined);
    try {
      await onPost(body);
      setBody('');
    } catch (error) {
      if (error instanceof ApiError && error.fields.body) setError(error.fields.body);
      else onError(error);
    } finally {
      setSaving(false);
    }
  };

  return (
    <form onSubmit={submit} className="mb-3 space-y-2">
      <label htmlFor={id} className="block text-sm font-medium">{t('comments.body')}</label>
      <textarea id={id} value={body} onChange={(event) => setBody(event.target.value)}
        className="input block w-full" rows={3} disabled={saving} />
      <FieldError message={error} />
      <button type="submit" className="btn-primary" disabled={saving}>{t('comments.post')}</button>
    </form>
  );
}

export function CommentLine({ entry, onRemove, onError }: {
  entry: Comment;
  onRemove: (id: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const { dialog, ask } = useConfirm();
  const remove = () => ask({
    label: t('comments.remove'),
    text: t('comments.confirm'),
    danger: true,
    onYes: () => { void onRemove(entry.id).catch(onError); },
  });
  return (
    <li className="px-4 py-2">
      <div className="flex flex-wrap justify-between gap-2">
        <span className="font-medium">{entry.user}</span>
        <time className="text-slate-500">{moment(entry.at)}</time>
      </div>
      <p className="mt-1 whitespace-pre-wrap wrap-anywhere">{entry.body}</p>
      {entry.removable && <button type="button" className="btn mt-2" onClick={remove}>{t('comments.remove')}</button>}
      {dialog}
    </li>
  );
}
