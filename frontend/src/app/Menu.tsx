import { type ReactNode, useState } from 'react';
import type { Meta } from '../api/api';
import Icon, { MenuIcon } from '../components/Icon';
import Tip from '../components/Tip';
import { t } from '../lib/i18n';
import { href } from './route';
import { recallList, rememberList, toggled } from '../lib/stored';

const FOLDED = 'menu_folded';

type Props = {
  meta: Meta;
  /** The address of what's being looked at. */
  current?: string;
  /** Only the icons, on a wide screen. */
  narrow?: boolean;
};

const link =
  'group flex min-h-8 pointer-coarse:min-h-10 items-center gap-2 rounded-md px-2.5 text-sm text-slate-700 hover:bg-slate-100 aria-[current=page]:bg-brand-50 aria-[current=page]:font-semibold aria-[current=page]:text-brand-700';

type Entry = { href: string; label: string; icon: string | null; group: string | null };

/**
 * What has no group first, resources then pages, then each group in the order
 * it first appears.
 */
function grouped(meta: Meta) {
  const resources: Entry[] = meta.resources.filter((r) => r.in_menu).map((r) => ({ ...r, href: href(r.name) }));
  const pages: Entry[] = meta.pages.map((p) => ({ ...p, href: href(`_pages/${p.key}`) }));
  const boards: Entry[] = (meta.dashboards ?? []).map((board) => ({ ...board, href: href(`_dashboards/${board.key}`) }));
  const groups = new Map<string, { heading: string; members: Entry[] }>();
  const add = (key: string, heading: string, entry: Entry) => {
    const group = groups.get(key) ?? { heading, members: [] };
    group.members.push(entry);
    groups.set(key, group);
  };
  for (const r of resources.filter((r) => !r.group)) add('resources', t('app.resources'), r);
  for (const p of pages.filter((p) => !p.group)) add('pages', t('app.pages'), p);
  for (const board of boards.filter((board) => !board.group)) add('pages', t('app.pages'), board);
  for (const e of [...resources, ...pages, ...boards]) if (e.group) add(`group:${e.group}`, e.group, e);
  return [...groups];
}

export default function Menu({ meta, current, narrow }: Props) {
  const here = (href: string) => (href === current ? 'page' : undefined);
  // The groups folded away, kept for next time.
  const [folded, setFolded] = useState(() => recallList(FOLDED));
  const fold = (key: string) => {
    const next = toggled(folded, key);
    setFolded(next);
    rememberList(FOLDED, next);
  };
  // Room for icons only if anything has one, so the labels line up.
  const icons = [...meta.resources.filter((r) => r.in_menu), ...meta.pages, ...(meta.dashboards ?? [])].some((e) => e.icon);
  const entry = (to: string, label: string, drawn: ReactNode) => (
    <Tip key={to} text={narrow ? label : undefined} side="right" className="flex flex-col">
      <a href={to} aria-current={here(to)} className={`${link} ${narrow ? 'md:justify-center md:px-0' : ''}`}>
        {(icons || narrow) && (
          <span aria-hidden="true" className={`grid w-4 shrink-0 place-items-center ${icons ? '' : 'max-md:hidden'}`}>
            {/* Collapsed, one without an icon is known by its first letter. */}
            {drawn ?? (narrow && <span className="max-md:hidden">{[...label][0]?.toUpperCase()}</span>)}
          </span>
        )}
        <span className={narrow ? 'md:sr-only' : undefined}>{label}</span>
      </a>
    </Tip>
  );
  return (
    <nav className="flex flex-col gap-3">
      {meta.dashboard && entry(href(), t('app.dashboard'), icons || narrow ? <Icon name="home" /> : null)}
      {grouped(meta).map(([key, { heading, members }]) => {
        // Only the icons are left when narrow, so nothing is folded then; nor
        // is the group of the page being looked at, so it can be found.
        const open = narrow || !folded.includes(key) || members.some((e) => e.href === current);
        return (
          <div key={key} className={`flex flex-col gap-0.5 ${narrow ? 'md:border-t md:border-slate-200 md:pt-2' : ''}`}>
            <button
              type="button"
              aria-expanded={open}
              onClick={() => fold(key)}
              className={`flex cursor-pointer items-center gap-1 px-2.5 pb-0.5 text-left text-xs font-medium text-slate-500 hover:text-slate-800 ${narrow ? 'md:sr-only' : ''}`}
            >
              <span aria-hidden className={`inline-block transition-transform ${open ? 'rotate-90' : ''}`}>›</span>
              {heading}
            </button>
            {open && members.map((e) => entry(e.href, e.label, e.icon ? <MenuIcon icon={e.icon} /> : null))}
          </div>
        );
      })}
      {meta.status_page && entry(href('status'), t('configuration.title'), null)}
      {meta.roles && (
        <div className={`flex flex-col gap-0.5 ${narrow ? 'md:border-t md:border-slate-200 md:pt-2' : ''}`}>
          {entry(href('_roles'), t('roles.title'), icons || narrow ? <Icon name="check" /> : null)}
        </div>
      )}
    </nav>
  );
}
