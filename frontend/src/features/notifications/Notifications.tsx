import { type ToggleEvent, useEffect, useId, useRef, useState } from 'react';
import { request } from '../../api/api';
import { MenuIcon } from '../../components/Icon';
import { locale, t } from '../../lib/i18n';
import { apiPath, pagePath } from '../../lib/panelPath';
import { segment } from '../../lib/ids.ts';

type Level = 'info' | 'success' | 'warning' | 'error';
type Notice = {
  id: string;
  title: string;
  body: string | null;
  level: Level;
  created_at: string;
  read: boolean;
  record: { resource: string; id: string } | null;
};
export type Page = { notifications: Notice[]; more: boolean };

const TONE: Record<Level, string> = {
  info: 'bg-slate-100 text-slate-700',
  success: 'bg-green-100 text-green-800',
  warning: 'bg-amber-100 text-amber-800',
  error: 'bg-red-100 text-red-800',
};

export default function Notifications() {
  const [count, setCount] = useState(0);
  const [open, setOpen] = useState(false);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    let active = true;
    let pending: AbortController | undefined;
    const refresh = () => {
      if (document.hidden || pending) return;
      pending = new AbortController();
      void request<{ unread: number }>(apiPath('notifications/unread'), 'GET', undefined, { signal: pending.signal })
        .then(({ unread }) => { if (active) setCount(unread); })
        .catch(() => { /* The inbox shows failures when opened. */ })
        .finally(() => { pending = undefined; });
    };
    refresh();
    const timer = window.setInterval(refresh, 30_000);
    document.addEventListener('visibilitychange', refresh);
    return () => {
      active = false;
      pending?.abort();
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', refresh);
    };
  }, [revision]);

  const badge = count >= 100 ? '99+' : String(count);
  const label = count ? t('notifications.with_unread', { unread: badge }) : t('notifications.title');
  const panelId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  // Under the bell, its right edge in line with the button's, and kept inside the window.
  const place = (event: ToggleEvent<HTMLDivElement>) => {
    setOpen(event.newState === 'open');
    const at = trigger.current?.getBoundingClientRect();
    if (!at || event.newState !== 'open') return;
    const box = event.currentTarget;
    const gap = 6;
    const top = at.bottom + gap;
    box.style.top = `${top}px`;
    box.style.maxHeight = `${Math.max(0, window.innerHeight - top - gap)}px`;
    box.style.left = `${Math.max(gap, Math.min(at.right - box.offsetWidth, window.innerWidth - box.offsetWidth - gap))}px`;
  };
  return (
    <>
      <button ref={trigger} type="button" popoverTarget={panelId} className="btn-icon relative" aria-label={label} title={label}>
        <MenuIcon icon="heroicon:bell" />
        {count > 0 && (
          <span aria-hidden="true" className="absolute -end-1.5 -top-1.5 min-w-4 rounded-full bg-brand-700 px-1 text-center text-[10px] font-semibold leading-4 text-white">
            {badge}
          </span>
        )}
      </button>
      <div
        ref={panel}
        id={panelId}
        popover="auto"
        onToggle={place}
        role="group"
        aria-label={t('notifications.title')}
        className="popup fixed inset-auto m-0 w-96 max-w-[calc(100vw-1rem)] overflow-y-auto rounded-md p-3 text-sm text-slate-900"
      >
        {open && <Inbox onClose={() => panel.current?.hidePopover()} onRead={() => setRevision((value) => value + 1)} />}
      </div>
    </>
  );
}

function Inbox({ onClose, onRead }: { onClose: () => void; onRead: () => void }) {
  const [page, setPage] = useState(1);
  const [reload, setReload] = useState(0);
  const [contents, setContents] = useState<Page>();
  const [error, setError] = useState('');
  const [marking, setMarking] = useState<string>();

  useEffect(() => {
    const controller = new AbortController();
    request<Page>(`${apiPath('notifications')}?page=${page}`, 'GET', undefined, { signal: controller.signal })
      .then(setContents)
      .catch(() => { if (!controller.signal.aborted) setError(t('notifications.load_failed')); });
    return () => controller.abort();
  }, [page, reload]);

  const navigate = (target: number) => {
    setContents(undefined);
    setError('');
    if (target === page) setReload((value) => value + 1);
    else setPage(target);
  };

  async function mark(item: Notice) {
    if (marking) return;
    setMarking(item.id);
    setError('');
    try {
      await request(apiPath(`notifications/${encodeURIComponent(item.id)}/read`), 'PATCH');
      setContents((previous) => previous && {
        ...previous,
        notifications: previous.notifications.map((notice) => notice.id === item.id ? { ...notice, read: true } : notice),
      });
      onRead();
    } catch {
      setError(t('notifications.read_failed'));
    } finally {
      setMarking(undefined);
    }
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-base font-semibold">{t('notifications.title')}</h2>
        <button type="button" className="btn text-xs" disabled={marking !== undefined} onClick={() => navigate(1)}>
          {t('notifications.refresh')}
        </button>
      </div>
      {error && <p role="alert" className="text-red-700">{error}</p>}
      {!contents && !error && <p role="status" className="text-slate-600">{t('app.loading')}</p>}
      {contents?.notifications.length === 0 && <p className="text-slate-600">{t('notifications.empty')}</p>}
      {!!contents?.notifications.length && (
        <ol className="divide-y divide-slate-200 overflow-y-auto border-y border-slate-200">
          {contents.notifications.map((item) => (
            <li key={item.id} className={`space-y-2 px-2.5 py-3 ${item.read ? '' : 'bg-brand-50'}`}>
              <div className="flex flex-wrap items-center gap-2">
                <span className={`rounded px-1.5 py-0.5 text-xs ${TONE[item.level] ?? TONE.info}`}>
                  {t(`notifications.level_${item.level}`)}
                </span>
                <time className="text-xs text-slate-600" dateTime={item.created_at}>
                  {new Date(item.created_at).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' })}
                </time>
                {!item.read && <span className="ms-auto text-xs font-semibold text-brand-800">{t('notifications.unread')}</span>}
              </div>
              <p className="break-words font-semibold">{item.title}</p>
              {item.body && <p className="whitespace-pre-wrap break-words text-slate-700">{item.body}</p>}
              <div className="flex flex-wrap items-center gap-3">
                {item.record && (
                  <a className="text-sm font-medium text-brand-800 hover:underline"
                    href={pagePath(`${encodeURIComponent(item.record.resource)}/${segment(item.record.id)}`)}
                    onClick={onClose}>
                    {t('notifications.open_record')}
                  </a>
                )}
                {!item.read && (
                  <button type="button" className="btn text-xs" disabled={marking !== undefined} onClick={() => void mark(item)}>
                    {t('notifications.mark_read')}
                  </button>
                )}
              </div>
            </li>
          ))}
        </ol>
      )}
      {contents && (page > 1 || contents.more) && (
        <nav aria-label={t('notifications.pages')} className="flex justify-between gap-2">
          <button type="button" className="btn text-xs" disabled={page === 1 || marking !== undefined} onClick={() => navigate(page - 1)}>
            {t('notifications.newer')}
          </button>
          <button type="button" className="btn text-xs" disabled={!contents.more || marking !== undefined} onClick={() => navigate(page + 1)}>
            {t('notifications.older')}
          </button>
        </nav>
      )}
    </div>
  );
}
