import { type FormEvent, useEffect, useState } from 'react';
import { ApiError, endpoint, request, type Resource } from '../../api/api';
import { go, href } from '../../app/route';
import useConfirm from '../../components/useConfirm';
import { t } from '../../lib/i18n';
import { recallChosen, rememberChosen } from './chosenColumns';
import { keptQuery, type SavedView, usableQuery } from './savedViews';

type Props = {
  resource: Resource;
  onError: (e: unknown) => void;
};

/** A menu of the lists saved under a name: open one, or save this one. */
export default function ViewsMenu({ resource, onError }: Props) {
  const [views, setViews] = useState<SavedView[]>();
  const [name, setName] = useState('');
  const [shared, setShared] = useState(false);
  const [problem, setProblem] = useState('');
  // The view being renamed, and what it is to be called.
  const [renaming, setRenaming] = useState<{ id: SavedView['id']; name: string }>();
  const { ask, dialog } = useConfirm();
  const url = `${endpoint(resource)}/views`;

  const load = () =>
    request<{ views: SavedView[] }>(url)
      .then((found) => setViews(found.views))
      .catch(onError);
  useEffect(() => void load(), []);

  const open = (view: SavedView) => {
    // The columns are kept like any choice of them; none is the app's own.
    rememberChosen(resource.name, view.columns ?? undefined);
    const query = usableQuery(view.query, resource);
    go(href(resource.name) + (query ? `?${query}` : ''), '', { revisit: true });
  };

  const save = (e: FormEvent) => {
    e.preventDefault();
    setProblem('');
    request<SavedView>(url, 'POST', {
      name,
      shared,
      query: keptQuery(location.search),
      columns: recallChosen(resource.name) ?? null,
    })
      .then(() => {
        setName('');
        setShared(false);
        return load();
      })
      .catch((error) =>
        error instanceof ApiError && error.status === 422 ? setProblem(error.fields.name ?? error.message) : onError(error),
      );
  };

  const change = (view: SavedView, body: Partial<Pick<SavedView, 'name' | 'shared'>>) =>
    request(`${url}/${view.id}`, 'PATCH', body).then(load).catch(onError);

  const finishRename = (view: SavedView) => {
    const next = renaming?.name.trim();
    setRenaming(undefined);
    if (next && next !== view.name) change(view, { name: next });
  };

  const remove = (view: SavedView) =>
    ask({
      label: t('views.delete', { name: view.name }),
      text: t('views.confirm_delete', { name: view.name }),
      danger: true,
      onYes: () => void request(`${url}/${view.id}`, 'DELETE').then(load).catch(onError),
    });

  return (
    <details className="relative">
      <summary className="btn cursor-pointer list-none">{t('views.title')}</summary>
      <div className="absolute right-0 z-30 mt-1 w-72 rounded-md border border-slate-200 bg-white p-2 shadow-lg">
        {views?.length === 0 && <p className="px-1 py-1 text-sm text-slate-500">{t('views.none')}</p>}
        <ul className="max-h-64 overflow-y-auto">
          {views?.map((view) => (
            <li key={view.id} className="flex items-center gap-1 rounded px-1 py-1 hover:bg-slate-50">
              {renaming?.id === view.id ? (
                <input
                  className="input min-w-0 flex-1"
                  autoFocus
                  maxLength={80}
                  value={renaming.name}
                  aria-label={t('views.rename', { name: view.name })}
                  onChange={(e) => setRenaming({ id: view.id, name: e.target.value })}
                  onBlur={() => finishRename(view)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') finishRename(view);
                    if (e.key === 'Escape') setRenaming(undefined);
                  }}
                />
              ) : (
                <button type="button" className="min-w-0 flex-1 truncate text-left text-sm" onClick={() => open(view)}>
                  {view.name}
                  {view.shared && <span className="ml-1 text-xs text-slate-500">· {t('views.shared_tag')}</span>}
                </button>
              )}
              {view.mine && (
                <span className="flex shrink-0 items-center gap-1">
                  {resource.views?.share && (
                    <input
                      type="checkbox"
                      checked={view.shared}
                      aria-label={t('views.share', { name: view.name })}
                      onChange={() => change(view, { shared: !view.shared })}
                    />
                  )}
                  <button type="button" className="px-1 text-slate-500" aria-label={t('views.rename', { name: view.name })} onClick={() => setRenaming({ id: view.id, name: view.name })}>✎</button>
                  <button type="button" className="px-1 text-red-600" aria-label={t('views.delete', { name: view.name })} onClick={() => remove(view)}>×</button>
                </span>
              )}
            </li>
          ))}
        </ul>
        <form onSubmit={save} className="mt-2 space-y-2 border-t border-slate-200 pt-2">
          <p className="text-sm font-medium">{t('views.save_current')}</p>
          <input
            className="input w-full"
            value={name}
            maxLength={80}
            placeholder={t('views.name')}
            aria-label={t('views.name')}
            onChange={(e) => setName(e.target.value)}
          />
          {problem && <p role="alert" className="text-sm text-red-700">{problem}</p>}
          {resource.views?.share && (
            <label className="flex items-center gap-2 text-sm">
              <input type="checkbox" checked={shared} onChange={(e) => setShared(e.target.checked)} />
              {t('views.shared')}
            </label>
          )}
          <button type="submit" className="btn-primary w-full" disabled={!name.trim()}>{t('views.save')}</button>
        </form>
      </div>
      {dialog}
    </details>
  );
}
