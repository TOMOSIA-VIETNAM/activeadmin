import { apiPath } from '../lib/panelPath';
import Icon from '../components/Icon';
import Tip from '../components/Tip';
import { type KeyboardEvent, useEffect, useState } from 'react';
import { type Id, request, shortId } from '../api/api';
import { t } from '../lib/i18n';
import { go, href } from './route';
import KeyHint from '../components/KeyHint';
import { segment } from '../lib/ids.ts';

type Group = {
  resource: string;
  label: string;
  results: { id: Id; title: string | null; resource?: string }[];
  /** Whether the resource's own list has more. */
  more: boolean;
  /** Why this resource couldn't be searched. */
  error?: string;
};

/** A button in the menu, and the box it opens to search every resource. */
export default function GlobalSearch({ narrow, onError }: { narrow?: boolean; onError: (e: unknown) => void }) {
  const [open, setOpen] = useState(false);

  return (
    <>
      <Tip text={narrow ? t('search.open') : undefined} side="right" className="flex flex-col md:mb-3">
        <button
          type="button"
          data-hotkey="global_search"
          aria-expanded={open}
          className={`btn w-full justify-between text-slate-500 ${narrow ? 'md:justify-center md:px-0' : ''}`}
          onClick={() => setOpen((now) => !now)}
        >
          <span className="flex items-center gap-2">
            <Icon name="search" />
            <span className={narrow ? 'md:sr-only' : undefined}>{t('search.open')}</span>
          </span>
          <KeyHint action="global_search" className={`max-md:hidden pointer-coarse:hidden ${narrow ? 'md:hidden' : ''}`} />
        </button>
      </Tip>
      {open && <Panel onClose={() => setOpen(false)} onError={onError} />}
    </>
  );
}

function Panel({ onClose, onError }: { onClose: () => void; onError: (e: unknown) => void }) {
  const [text, setText] = useState('');
  const [found, setFound] = useState<{ for: string; groups: Group[] }>();
  const [at, setAt] = useState(0);
  // The keyboard goes back to where it was.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    return () => { if (!document.activeElement || document.activeElement === document.body) opener?.focus(); };
  }, []);
  const wanted = text.trim();

  useEffect(() => {
    if (!wanted) return setFound(undefined);
    // A slower, older response must not overwrite a newer one.
    let stale = false;
    const timer = setTimeout(() => {
      request<Group[]>(apiPath(`search?${new URLSearchParams({ q: wanted })}`))
        .then((groups) => {
          if (stale) return;
          setFound({ for: wanted, groups });
          setAt(0);
        })
        .catch(onError);
    }, 200);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [wanted]);

  // Every line that leads somewhere, in the order they're shown.
  const links = (found?.groups ?? []).flatMap((g) => [
    ...g.results.map((r) => href(`${r.resource ?? g.resource}/${segment(r.id)}`)),
    ...(g.more ? [href(`${g.resource}?${new URLSearchParams({ q: found!.for })}`)] : []),
  ]);

  useEffect(() => {
    document.getElementById(`found-${at}`)?.scrollIntoView({ block: 'nearest' });
  }, [at]);

  const visit = (link: string) => {
    onClose();
    go(link);
  };

  const key = (event: KeyboardEvent) => {
    if (event.key === 'Tab') {
      // The box is all there is to stop at: the page behind isn't.
      event.preventDefault();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      setAt((now) => Math.min(Math.max(now + step, 0), links.length - 1));
    } else if (event.key === 'Enter' && links[at]) {
      event.preventDefault();
      visit(links[at]);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
    }
  };

  let line = 0;
  const item = (content: React.ReactNode) => {
    const i = line++;
    return (
      <li
        key={links[i]}
        id={`found-${i}`}
        role="option"
        aria-selected={i === at}
        className={`cursor-pointer px-4 py-2 ${i === at ? 'bg-brand-50 text-brand-700' : 'text-slate-700'}`}
        onClick={() => visit(links[i])}
        onMouseEnter={() => setAt(i)}
      >
        {content}
      </li>
    );
  };

  return (
    <div className="fixed inset-0 z-20 bg-ink/40 p-4 pt-[10vh]" onClick={onClose}>
      <div
        role="dialog"
        data-shortcut-modal
        aria-modal="true"
        aria-label={t('search.open')}
        className="mx-auto max-w-xl overflow-hidden rounded-lg bg-white shadow-xl"
        onClick={(e) => e.stopPropagation()}
      >
        <input
          autoFocus
          role="combobox"
          aria-expanded={links.length > 0}
          aria-controls="found"
          aria-activedescendant={links.length > 0 ? `found-${at}` : undefined}
          autoComplete="off"
          className="w-full border-b border-slate-200 px-4 py-3 outline-none"
          placeholder={t('search.placeholder')}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={key}
        />
        <ul id="found" role="listbox" className="max-h-[60vh] overflow-y-auto text-sm">
          {found?.groups.map((g) => (
            <li key={g.resource} role="presentation">
              <p className="px-4 pb-1 pt-3 text-xs font-medium text-slate-500">{g.label}</p>
              {g.error && (
                <p role="alert" className="px-4 py-2 text-slate-500">
                  {g.error}
                </p>
              )}
              <ul role="group" aria-label={g.label}>
                {g.results.map((r) =>
                  item(
                    <span className="flex justify-between gap-4">
                      <span className="truncate">{r.title ?? `${g.label} #${shortId(r.id)}`}</span>
                      <span className="shrink-0 text-slate-400">#{shortId(r.id)}</span>
                    </span>,
                  ),
                )}
                {g.more && item(<span className="text-brand-600">{t('search.more', { resource: g.label })}</span>)}
              </ul>
            </li>
          ))}
        </ul>
        {found && found.groups.length === 0 && <p className="px-4 py-6 text-center text-sm text-slate-500">{t('list.no_match')}</p>}
      </div>
    </div>
  );
}
