import { type CSSProperties, type KeyboardEvent, type PointerEvent, useEffect, useId, useRef, useState } from 'react';
import type { Meta, NoticeContent } from '../api/api';
import Icon from '../components/Icon';
import Mark from '../components/Mark';
import Tip from '../components/Tip';
import { rtl, t } from '../lib/i18n';
import { panelBase } from '../lib/panelPath';
import { savedSidebarWidth, sidebarLimit } from '../lib/sidebarWidth';
import { recall, remember } from '../lib/stored';
import GlobalSearch from './GlobalSearch';
import Menu from './Menu';
import { href } from './route';

type Props = {
  meta: Meta;
  current: string;
  open: boolean;
  onOpen: (open: boolean) => void;
  onError: (error: unknown) => void;
  onDone: (notice: NoticeContent) => void;
};

type Drag = { id: number; x: number; from: number; width: number };

export default function Sidebar({ meta, current, open, onOpen, onError, onDone }: Props) {
  const sidebar = meta.layout.sidebar;
  const widthKey = `sidebar_width:${panelBase()}`;
  const menuId = useId();
  const sidebarId = useId();
  const toggle = useRef<HTMLButtonElement>(null);
  const drag = useRef<Drag>(null);
  const [preview, setPreview] = useState<number>();
  const [width, setWidth] = useState(() => savedSidebarWidth(recall(widthKey), sidebar));
  const [narrow, setNarrow] = useState(() => recall('sidebar') === 'narrow');
  const [viewport, setViewport] = useState(() => window.innerWidth);
  useEffect(() => {
    const measure = () => setViewport(window.innerWidth);
    window.addEventListener('resize', measure);
    return () => window.removeEventListener('resize', measure);
  }, []);

  const limit = sidebarLimit(viewport, sidebar);
  const shown = Math.min(preview ?? width, limit);
  const clamp = (pixels: number) => Math.min(limit, Math.max(sidebar.min_width, pixels));
  const save = (pixels: number) => {
    setWidth(pixels);
    remember(widthKey, String(pixels));
  };
  const collapse = () => {
    remember('sidebar', narrow ? 'wide' : 'narrow');
    setNarrow(!narrow);
  };
  const start = (event: PointerEvent<HTMLDivElement>) => {
    if (!event.isPrimary || event.button !== 0) return;
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { id: event.pointerId, x: event.clientX, from: shown, width: shown };
  };
  const move = (event: PointerEvent<HTMLDivElement>) => {
    const active = drag.current;
    if (active?.id !== event.pointerId) return;
    const moved = (event.clientX - active.x) * (rtl() ? -1 : 1);
    active.width = clamp(Math.round(active.from + moved));
    setPreview(active.width);
  };
  const finish = (event: PointerEvent<HTMLDivElement>, keep: boolean) => {
    const active = drag.current;
    if (active?.id !== event.pointerId) return;
    drag.current = null;
    setPreview(undefined);
    if (keep && active.width !== active.from) save(active.width);
  };

  const resizeWithKey = (event: KeyboardEvent<HTMLDivElement>) => {
    let next: number;
    switch (event.key) {
      case 'ArrowLeft': next = clamp(shown + (rtl() ? 16 : -16)); break;
      case 'ArrowRight': next = clamp(shown + (rtl() ? -16 : 16)); break;
      case 'Home': next = sidebar.min_width; break;
      case 'End': next = limit; break;
      default: return;
    }
    event.preventDefault();
    if (next !== shown) save(next);
  };

  return (
    <aside
      id={sidebarId}
      className={`relative shrink-0 border-b border-slate-200 bg-white md:sticky md:top-0 md:z-20 md:h-screen md:border-b-0 md:border-e print:hidden ${narrow ? 'md:w-14' : 'md:w-[var(--sidebar-width)]'}`}
      style={{ '--sidebar-width': `${shown}px` } as CSSProperties}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !event.defaultPrevented && open && toggle.current?.offsetParent) {
          onOpen(false);
          toggle.current.focus();
        }
      }}
    >
      <div className={`flex flex-col p-3 md:h-full md:overflow-y-auto ${narrow ? 'md:px-2' : ''}`}>
        <div className={`mb-4 flex min-w-0 items-center justify-between gap-3 md:mb-3 ${narrow ? 'md:flex-col md:gap-2' : ''}`}>
          <a href={href()} className={`flex min-w-0 items-center gap-2 px-1 text-base font-bold tracking-tight text-slate-900 ${narrow ? 'md:mx-auto md:px-0' : ''}`}>
            <Mark title={meta.title} />
            <span className={`truncate ${narrow ? 'md:sr-only' : ''}`}>{meta.title}</span>
          </a>
          <Tip text={narrow ? t('app.expand') : t('app.collapse')} side={narrow ? 'right' : 'top'} className="inline-flex shrink-0 max-md:hidden">
            <button type="button" className="btn-icon" aria-label={narrow ? t('app.expand') : t('app.collapse')}
              aria-pressed={narrow} aria-controls={menuId} onClick={collapse}>
              <Icon name="sidebar" />
            </button>
          </Tip>
          <button ref={toggle} type="button" className="btn-icon size-10 shrink-0 md:hidden" aria-label={t('app.menu')}
            aria-expanded={open} aria-controls={menuId} onClick={() => onOpen(!open)}>
            <Icon name={open ? 'close' : 'menu'} />
          </button>
        </div>
        {meta.search && <GlobalSearch narrow={narrow} onError={onError} />}
        <div id={menuId} className={`${open ? 'flex' : 'hidden'} flex-col max-md:pt-4 md:flex md:flex-1`}>
          <Menu meta={meta} current={current} narrow={narrow} onError={onError} onDone={onDone} />
        </div>
      </div>
      {sidebar.resizable && !narrow && (
        <div role="separator" tabIndex={0} aria-orientation="vertical" aria-label={t('app.resize_sidebar')}
          aria-controls={sidebarId} aria-valuemin={sidebar.min_width} aria-valuemax={limit} aria-valuenow={shown}
          className="group absolute inset-y-0 -end-1.5 hidden w-3 touch-none cursor-col-resize select-none md:block"
          onPointerDown={start} onPointerMove={move} onPointerUp={(event) => finish(event, true)}
          onPointerCancel={(event) => finish(event, false)} onLostPointerCapture={(event) => finish(event, false)}
          onKeyDown={resizeWithKey}>
          <span className="absolute inset-y-0 left-1/2 w-0.5 -translate-x-1/2 group-hover:bg-brand-button group-focus-visible:bg-brand-button" />
        </div>
      )}
    </aside>
  );
}
