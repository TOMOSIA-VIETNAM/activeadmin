import type { Meta } from './api';
import { t } from './i18n';
import { href } from './route';

type Props = {
  meta: Meta;
  /** The address of what's being looked at. */
  current?: string;
};

const link =
  'group flex min-h-10 items-center gap-3 rounded-lg px-3 text-sm text-slate-700 hover:bg-slate-100 aria-[current=page]:bg-brand-50 aria-[current=page]:font-semibold aria-[current=page]:text-brand-700';

type Entry = { href: string; label: string; icon: string | null; group: string | null };

/** A stop on the line: filled where you are. */
const Stop = () => (
  <span aria-hidden="true" className="grid w-4 shrink-0 place-items-center">
    <span className="size-2.5 rounded-full border-2 border-slate-300 group-aria-[current=page]:border-brand-600 group-aria-[current=page]:bg-brand-600" />
  </span>
);

/**
 * What has no group first, resources then pages, then each group in the order
 * it first appears.
 */
function grouped(meta: Meta) {
  const resources: Entry[] = meta.resources.map((r) => ({ ...r, href: href(r.name) }));
  const pages: Entry[] = meta.pages.map((p) => ({ ...p, href: href(`_pages/${p.key}`) }));
  const groups = new Map<string, { heading: string; members: Entry[] }>();
  const add = (key: string, heading: string, entry: Entry) => {
    const group = groups.get(key) ?? { heading, members: [] };
    group.members.push(entry);
    groups.set(key, group);
  };
  for (const r of resources.filter((r) => !r.group)) add('resources', t('app.resources'), r);
  for (const p of pages.filter((p) => !p.group)) add('pages', t('app.pages'), p);
  for (const e of [...resources, ...pages]) if (e.group) add(`group:${e.group}`, e.group, e);
  return [...groups];
}

export default function Menu({ meta, current }: Props) {
  const here = (href: string) => (href === current ? 'page' : undefined);
  return (
    <nav className="flex flex-col gap-4">
      {meta.dashboard && (
        <a href={href()} aria-current={here(href())} className={link}>
          <Stop />
          {t('app.dashboard')}
        </a>
      )}
      {grouped(meta).map(([key, { heading, members }]) => (
        <div key={key} className="flex flex-col gap-1">
          <p className="px-3 pb-1 text-xs font-medium text-slate-500">{heading}</p>
          {members.map((e) => (
            <a key={e.href} href={e.href} aria-current={here(e.href)} className={link}>
              {e.icon ? <span aria-hidden="true" className="w-4 shrink-0 text-center">{e.icon}</span> : <Stop />}
              {e.label}
            </a>
          ))}
        </div>
      ))}
    </nav>
  );
}
