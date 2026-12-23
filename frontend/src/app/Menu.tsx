import { type ReactNode, useEffect, useRef, useState } from 'react';
import KeyHint from '../components/KeyHint';
import { keyChord, shortcutModal, typingIn } from '../lib/hotkeys';
import { type MenuRef, type MenuSection, type Meta, type NoticeContent, type Resource } from '../api/api';
import Icon, { MenuIcon } from '../components/Icon';
import ResourceAccent from '../components/ResourceAccent';
import Tip from '../components/Tip';
import useStandaloneAction from '../features/actions/useStandaloneAction';
import { MenuSlot } from '../features/slots/Slots';
import { t } from '../lib/i18n';
import { recallList, rememberList, toggled } from '../lib/stored';
import { clusterPath } from '../lib/panelPath';
import { href, follow as open } from './route';
import { ICON_TONE } from './menuTone';

const FOLDED = 'menu_folded';
const OPENED = 'menu_opened';

type Props = {
  meta: Meta;
  /** The address of what's being looked at. */
  current?: string;
  /** Only the icons, on a wide screen. */
  narrow?: boolean;
  onError: (error: unknown) => void;
  onDone: (message: NoticeContent) => void;
};

const link =
  'group flex min-h-8 pointer-coarse:min-h-10 items-center gap-2 rounded-md px-2.5 text-sm text-slate-700 hover:bg-slate-100 aria-[current=page]:bg-brand-50 aria-[current=page]:font-semibold aria-[current=page]:text-brand-700';

type Entry = {
  href: string;
  label: string;
  icon: string | null;
  color?: MenuRef['color'];
  accent?: string | null;
  hotkey?: string;
  resourceLink?: boolean;
  external?: boolean;
  group: string | null;
  children?: Entry[];
  action?: { resource: string; key: string };
  slot?: string;
};

const isSection = (entry: MenuSection | MenuRef): entry is MenuSection =>
  Array.isArray(entry.items)
  && !('group' in entry && entry.group)
  && !('href' in entry && entry.href)
  && !('resource' in entry && entry.resource)
  && !('action' in entry && entry.action)
  && !('slot' in entry && entry.slot);

const isGroup = (entry: MenuRef): entry is MenuRef & { key: string; label: string; items: MenuRef[] } =>
  entry.group === true && typeof entry.key === 'string' && typeof entry.label === 'string' && Array.isArray(entry.items);

const resourceEntry = (resource: Resource): Entry => ({
  href: href(resource.name), label: resource.label, icon: resource.icon, group: resource.group,
  accent: resource.color, hotkey: resource.hotkey ?? undefined, resourceLink: true,
});

const defaultResources = (meta: Meta) => meta.resources.filter((resource) => resource.in_menu).map(resourceEntry);

function resolve(meta: Meta, item: MenuRef, children = item.items?.flatMap((child) => {
    const resolved = resolve(meta, child);
    return resolved ? [resolved] : [];
  })): Entry | undefined {
  const shared = { color: item.color, hotkey: item.hotkey, group: null, children };
  if (item.slot) return { href: '', label: '', icon: null, slot: item.slot, group: null };
  if (item.action && item.resource) {
    const resource = meta.resources.find((other) => other.name === item.resource);
    const action = resource?.actions.find((other) => other.key === item.action && other.standalone);
    if (!resource || !action) return;
    return { ...shared, href: '', label: action.label, icon: item.icon ?? action.icon ?? null, action: { resource: resource.name, key: action.key } };
  }
  if (item.resource) {
    const resource = meta.resources.find((other) => other.name === item.resource);
    if (!resource) return;
    return { ...resourceEntry(resource), ...shared, icon: item.icon ?? resource.icon, hotkey: item.hotkey ?? resource.hotkey ?? undefined };
  }
  if (item.page) {
    const page = meta.pages.find((other) => other.key === item.page);
    if (!page) return;
    return { ...shared, href: href(`_pages/${page.key}`), label: page.label, icon: item.icon ?? page.icon };
  }
  if (item.dashboard) {
    const board = meta.dashboards?.find((other) => other.key === item.dashboard);
    if (!board) return;
    return { ...shared, href: href(`_dashboards/${board.key}`), label: board.label, icon: item.icon ?? board.icon };
  }
  if (item.href && item.label) return { ...shared, href: item.href, label: item.label, icon: item.icon ?? null, external: item.external };
}

/** Keep custom links below a clustered resource when the sidebar replaces its row. */
function sidebarEntries(meta: Meta, item: MenuRef): Entry[] {
  const children = item.items?.flatMap((child) => sidebarEntries(meta, child)) ?? [];
  const resource = item.resource;
  if (resource && !item.action && meta.clusters?.some((cluster) => cluster.resources.includes(resource))) {
    return children;
  }
  const entry = resolve(meta, item, children);
  return entry ? [entry] : [];
}

/**
 * What has no group first, resources then pages, then each group in the order
 * it first appears.
 */
function grouped(meta: Meta) {
  const resources = defaultResources(meta);
  const pages: Entry[] = meta.pages.filter((page) => !page.parent).map((p) => ({ ...p, href: href(`_pages/${p.key}`) }));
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

type Shortcut = { keys: string; label: string; href?: string; external?: boolean; action?: { resource: string; key: string } };

export function shortcutsOf(meta: Meta): Shortcut[] {
  const found = new Map<string, Shortcut>();
  const take = (item: Entry | undefined) => {
    if (!item) return;
    if (item.hotkey) {
      const label = item.resourceLink ? t('hotkeys.open_resource', { resource: item.label }) : item.label;
      found.set(item.hotkey, { keys: item.hotkey, label, href: item.href || undefined, external: item.external, action: item.action });
    }
    item.children?.forEach(take);
  };
  const walk = (items: MenuRef[]) => {
    for (const item of items) {
      if (isGroup(item)) walk(item.items);
      else take(resolve(meta, item));
    }
  };
  if (!meta.menu) defaultResources(meta).forEach(take);
  for (const resource of meta.resources) {
    if (meta.clusters?.some((cluster) => cluster.resources.includes(resource.name))) take(resourceEntry(resource));
  }
  for (const node of meta.menu ?? meta.menu_extension ?? []) {
    if (isSection(node)) walk(node.items);
    else take(resolve(meta, node));
  }
  for (const link of [...(meta.profile ?? []), ...(meta.header ?? [])]) take(resolve(meta, link));
  return [...found.values()];
}

export default function Menu({ meta, current, narrow, onError, onDone }: Props) {
  const here = (to: string) => (to === current ? 'page' : undefined);
  const [folded, setFolded] = useState(() => recallList(FOLDED));
  const [opened, setOpened] = useState(() => recallList(OPENED));
  const { choose: chooseAction, form } = useStandaloneAction(meta.resources, onError, onDone);
  const shortcuts = useRef<Shortcut[]>([]);
  shortcuts.current = shortcutsOf(meta);
  const fold = (key: string) => {
    const next = toggled(folded, key);
    setFolded(next);
    rememberList(FOLDED, next);
  };
  useEffect(() => {
    if (meta.hotkeys?.enabled === false) return;
    let pending: string[] = [];
    let timer = 0;
    const onKey = (event: KeyboardEvent) => {
      const key = keyChord(event);
      if (!key || !/^[a-z0-9]$/.test(key) || typingIn(event.target) || shortcutModal()) {
        pending = [];
        return;
      }
      pending.push(key);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => { pending = []; }, 800);
      const typed = pending.join(' ');
      const match = shortcuts.current.find((item) => item.keys === typed);
      if (match) {
        event.preventDefault();
        pending = [];
        if (match.action) chooseAction(match.action.resource, match.action.key);
        else if (match.external && match.href) window.open(match.href, '_blank', 'noopener');
        else if (match.href) open(match.href, '');
      } else if (!shortcuts.current.some((item) => item.keys.startsWith(`${typed} `) || item.keys === typed)) {
        pending = [];
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.clearTimeout(timer);
    };
  }, [meta]);

  const drawnIcon = (icon: string | null, color?: MenuRef['color']) =>
    icon ? <span className={color ? ICON_TONE[color] : undefined}><MenuIcon icon={icon} /></span> : null;
  const marked = (item: MenuRef): boolean => {
    if (isGroup(item)) return item.items.some(marked);
    const resolved = resolve(meta, item);
    return Boolean(resolved?.icon || resolved?.accent || resolved?.children?.some((child) => child.accent));
  };
  const declaredMenu = meta.menu ?? meta.menu_extension ?? [];
  const icons = Boolean(meta.clusters?.length) || declaredMenu.some((node) => isSection(node) ? Boolean(node.icon) || node.items.some(marked) : marked(node))
    || (!meta.menu && [...defaultResources(meta), ...meta.pages, ...(meta.dashboards ?? [])].some((e) => e.icon || ('accent' in e && e.accent)));
  const entry = (to: string, label: string, drawn: ReactNode, external = false, hotkey?: string) => (
    <Tip key={to} text={narrow ? label : undefined} side="right" className="flex flex-col">
      <a href={to} aria-current={here(to)} aria-description={external ? t('values.opens_new_tab') : undefined}
        target={external ? '_blank' : undefined} rel={external ? 'noopener noreferrer' : undefined}
        className={`${link} ${narrow ? 'md:justify-center md:px-0' : ''}`}>
        {(icons || narrow) && (
          <span aria-hidden="true" className={`grid w-4 shrink-0 place-items-center ${icons ? '' : 'max-md:hidden'}`}>
            {drawn ?? (narrow && <span className="max-md:hidden">{[...label][0]?.toUpperCase()}</span>)}
          </span>
        )}
        <span className={narrow ? 'md:sr-only' : 'min-w-0 md:truncate'}>{label}{external && <span aria-hidden="true"> ↗</span>}</span>
        <KeyHint menu={hotkey} className={`ms-auto text-slate-500 ${narrow ? 'md:hidden' : ''}`} />
      </a>
    </Tip>
  );
  const draw = (item: Entry, nested = false): ReactNode => {
    if (item.slot) return <MenuSlot key={item.slot} name={item.slot} />;
    const icon = nested ? null : drawnIcon(item.icon, item.color);
    const picture = item.accent ? (
      <span className="relative flex items-center">
        {icon}
        <span className={icon ? 'absolute -end-1 -bottom-1 flex' : 'flex'}>
          <ResourceAccent color={item.accent} />
        </span>
      </span>
    ) : icon;
    const row = item.action ? (
      <button type="button" key={`${item.action.resource}/${item.action.key}`} onClick={() => chooseAction(item.action!.resource, item.action!.key)}
        className={`${link} w-full cursor-pointer text-start ${narrow ? 'md:justify-center md:px-0' : ''}`}>
        {(icons || narrow) && <span aria-hidden="true" className="grid w-4 shrink-0 place-items-center">{picture}</span>}
        <span className={narrow ? 'md:sr-only' : 'min-w-0 md:truncate'}>{item.label}</span>
        <KeyHint menu={item.hotkey} className={`ms-auto text-slate-500 ${narrow ? 'md:hidden' : ''}`} />
      </button>
    ) : entry(item.href, item.label, picture, item.external, item.hotkey);
    if (!item.children?.length) return row;
    return (
      <div key={item.href || item.label}>
        {row}
        {item.children.map((child) => <div key={child.href || child.label} className={narrow ? undefined : 'ps-3'}>{draw(child, true)}</div>)}
      </div>
    );
  };
  const prefer = (list: string[], item: string, keep: boolean) => keep ? list.includes(item) ? list : [...list, item] : list.filter((other) => other !== item);
  const folder = (key: string, label: string, collapsed: boolean | undefined, members: ReactNode[], icon: string | null | undefined, addresses: string[]) => {
    const storedOpen = opened.includes(key) || (!folded.includes(key) && !collapsed);
    const open = narrow || storedOpen || addresses.some((to) => to === current);
    const choose = () => {
      const nextFolded = prefer(folded, key, storedOpen);
      const nextOpened = prefer(opened, key, !storedOpen);
      setFolded(nextFolded);
      setOpened(nextOpened);
      rememberList(FOLDED, nextFolded);
      rememberList(OPENED, nextOpened);
    };
    return (
      <div key={key} className={`flex flex-col gap-0.5 ${narrow ? 'md:border-t md:border-slate-200 md:pt-2' : ''}`}>
        <button type="button" aria-expanded={open} onClick={choose}
          className={`flex cursor-pointer items-center gap-1 px-2.5 pb-0.5 text-start text-xs font-medium text-slate-500 hover:text-slate-800 ${narrow ? 'md:sr-only' : ''}`}>
          <span aria-hidden className={`inline-block transition-transform ${open ? 'rotate-90 rtl:-rotate-90' : ''}`}>›</span>
          {icon && <MenuIcon icon={icon} />}
          <span className="min-w-0 md:truncate">{label}</span>
        </button>
        {open && members}
      </div>
    );
  };
  const addresses = (items: MenuRef[]): string[] => items.flatMap((item) => {
    if (isGroup(item)) return addresses(item.items);
    return sidebarEntries(meta, item).flatMap((entry) => [entry.href, ...(entry.children?.map((child) => child.href) ?? [])]);
  });
  const branch = (items: MenuRef[], sectionKey: string): ReactNode[] => {
    const nodes: ReactNode[] = [];
    for (const item of items) {
      if (isGroup(item)) {
        const members = branch(item.items, sectionKey);
        if (members.length) nodes.push(folder(`menu:${sectionKey}/${item.key}`, item.label, item.collapsed, members, null, addresses(item.items)));
      } else {
        nodes.push(...sidebarEntries(meta, item).map((entry) => draw(entry)));
      }
    }
    return nodes;
  };
  const declared = declaredMenu.flatMap((node): ReactNode[] => {
    if (!isSection(node)) {
      return sidebarEntries(meta, node).map((entry) => draw(entry));
    }
    const members = branch(node.items, node.key);
    if (!members.length) return [];
    return [folder(`menu:${node.key}`, node.label, node.collapsed, members, node.icon, addresses(node.items))];
  });
  return (
    <>
      <nav className="flex flex-col gap-3">
        {meta.dashboard && entry(href(), t('app.dashboard'), icons || narrow ? <Icon name="home" /> : null)}
        {!meta.menu && grouped(meta).map(([key, { heading, members }]) => {
          const open = narrow || !folded.includes(key) || members.some((e) => e.href === current);
          return (
            <div key={key} className={`flex flex-col gap-0.5 ${narrow ? 'md:border-t md:border-slate-200 md:pt-2' : ''}`}>
              <button
                type="button"
                aria-expanded={open}
                onClick={() => fold(key)}
                className={`flex cursor-pointer items-center gap-1 px-2.5 pb-0.5 text-start text-xs font-medium text-slate-500 hover:text-slate-800 ${narrow ? 'md:sr-only' : ''}`}
              >
                <span aria-hidden className={`inline-block transition-transform ${open ? 'rotate-90 rtl:-rotate-90' : ''}`}>›</span>
                <span className="min-w-0 md:truncate">{heading}</span>
              </button>
              {open && members.map((e) => draw(e))}
            </div>
          );
        })}
        {declared}
        {meta.clusters?.map((cluster) => entry(href(clusterPath(cluster.key)), cluster.label, <Icon name="layers" />))}
        {meta.status_page && entry(href('status'), t('configuration.title'), null)}
        {meta.audit_log && entry(href('_history'), t('audit.title'), icons || narrow ? <Icon name="file" /> : null)}
        {meta.webhook_log && entry(href('_webhooks'), t('webhooks.title'), icons || narrow ? <Icon name="file" /> : null)}
        {meta.developer_tools && entry(href('_developer'), t('developer.reference'), icons || narrow ? <Icon name="file" /> : null)}
        {meta.developer_tools && entry(href('_developer/columns'), t('developer.columns'), icons || narrow ? <Icon name="list" /> : null)}
        {meta.roles && (
          <div className={`flex flex-col gap-0.5 ${narrow ? 'md:border-t md:border-slate-200 md:pt-2' : ''}`}>
            {entry(href('_roles'), t('roles.title'), icons || narrow ? <Icon name="check" /> : null)}
          </div>
        )}
      </nav>
      {form}
    </>
  );
}
