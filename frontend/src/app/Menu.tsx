import { type ReactNode, useState } from 'react';
import type { MenuRef, MenuSection, Meta } from '../api/api';
import Icon, { MenuIcon } from '../components/Icon';
import Tip from '../components/Tip';
import { t } from '../lib/i18n';
import { href } from './route';
import { recallList, rememberList, toggled } from '../lib/stored';

const FOLDED = 'menu_folded';
const OPENED = 'menu_opened';

type Props = {
  meta: Meta;
  /** The address of what's being looked at. */
  current?: string;
  /** Only the icons, on a wide screen. */
  narrow?: boolean;
};

const link =
  'group flex min-h-8 pointer-coarse:min-h-10 items-center gap-2 rounded-md px-2.5 text-sm text-slate-700 hover:bg-slate-100 aria-[current=page]:bg-brand-50 aria-[current=page]:font-semibold aria-[current=page]:text-brand-700';

type Entry = { href: string; label: string; icon: string | null; group: string | null; external?: boolean };

const isSection = (entry: MenuSection | MenuRef): entry is MenuSection => 'items' in entry;

function resolve(meta: Meta, item: MenuRef): Entry | undefined {
  if (item.resource) {
    const resource = meta.resources.find((other) => other.name === item.resource);
    if (!resource) return;
    return { href: href(resource.name), label: resource.label, icon: resource.icon, group: null };
  }
  if (item.page) {
    const page = meta.pages.find((other) => other.key === item.page);
    if (!page) return;
    return { href: href(`_pages/${page.key}`), label: page.label, icon: page.icon, group: null };
  }
  if (item.dashboard) {
    const board = meta.dashboards?.find((other) => other.key === item.dashboard);
    if (!board) return;
    return { href: href(`_dashboards/${board.key}`), label: board.label, icon: board.icon, group: null };
  }
  if (item.href && item.label) return { href: item.href, label: item.label, icon: null, group: null, external: item.external };
}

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
  const [opened, setOpened] = useState(() => recallList(OPENED));
  const fold = (key: string) => {
    const next = toggled(folded, key);
    setFolded(next);
    rememberList(FOLDED, next);
  };
  // Room for icons only if anything has one, so the labels line up.
  const icons = meta.menu
    ? meta.menu.some((node) => (isSection(node) ? node.items : [node]).some((item) => resolve(meta, item)?.icon))
    : [...meta.resources.filter((r) => r.in_menu), ...meta.pages, ...(meta.dashboards ?? [])].some((e) => e.icon);
  const entry = (to: string, label: string, drawn: ReactNode, external = false) => (
    <Tip key={to} text={narrow ? label : undefined} side="right" className="flex flex-col">
      <a href={to} aria-current={here(to)} aria-description={external ? t('values.opens_new_tab') : undefined}
        target={external ? '_blank' : undefined} rel={external ? 'noopener noreferrer' : undefined}
        className={`${link} ${narrow ? 'md:justify-center md:px-0' : ''}`}>
        {(icons || narrow) && (
          <span aria-hidden="true" className={`grid w-4 shrink-0 place-items-center ${icons ? '' : 'max-md:hidden'}`}>
            {/* Collapsed, one without an icon is known by its first letter. */}
            {drawn ?? (narrow && <span className="max-md:hidden">{[...label][0]?.toUpperCase()}</span>)}
          </span>
        )}
        <span className={narrow ? 'md:sr-only' : undefined}>{label}{external && <span aria-hidden="true"> ↗</span>}</span>
      </a>
    </Tip>
  );
  const draw = (item: Entry) => entry(item.href, item.label, item.icon ? <MenuIcon icon={item.icon} /> : null, item.external);
  const declared = meta.menu?.flatMap((node) => {
    if (!isSection(node)) {
      const item = resolve(meta, node);
      return item ? [draw(item)] : [];
    }
    const members = node.items.flatMap((item) => {
      const resolved = resolve(meta, item);
      return resolved ? [resolved] : [];
    });
    if (!members.length) return [];
    const key = `menu:${node.key}`;
    const storedOpen = opened.includes(key) || (!folded.includes(key) && !node.collapsed);
    const open = narrow || storedOpen || members.some((item) => item.href === current);
    const prefer = (list: string[], item: string, keep: boolean) => keep ? list.includes(item) ? list : [...list, item] : list.filter((other) => other !== item);
    const choose = () => {
      const nextFolded = prefer(folded, key, storedOpen);
      const nextOpened = prefer(opened, key, !storedOpen);
      setFolded(nextFolded);
      setOpened(nextOpened);
      rememberList(FOLDED, nextFolded);
      rememberList(OPENED, nextOpened);
    };
    return [(
      <div key={key} className={`flex flex-col gap-0.5 ${narrow ? 'md:border-t md:border-slate-200 md:pt-2' : ''}`}>
        <button type="button" aria-expanded={open} onClick={choose}
          className={`flex cursor-pointer items-center gap-1 px-2.5 pb-0.5 text-left text-xs font-medium text-slate-500 hover:text-slate-800 ${narrow ? 'md:sr-only' : ''}`}>
          <span aria-hidden className={`inline-block transition-transform ${open ? 'rotate-90' : ''}`}>›</span>
          {node.label}
        </button>
        {open && members.map(draw)}
      </div>
    )];
  });
  return (
    <nav className="flex flex-col gap-3">
      {meta.dashboard && entry(href(), t('app.dashboard'), icons || narrow ? <Icon name="home" /> : null)}
      {declared ?? grouped(meta).map(([key, { heading, members }]) => {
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
