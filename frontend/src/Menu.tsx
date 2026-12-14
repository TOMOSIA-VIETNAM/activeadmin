import type { Meta } from './api';
import { t } from './i18n';
import { href } from './route';

type Props = {
  meta: Meta;
  /** The address of what's being looked at. */
  current?: string;
};

const link =
  'group flex min-h-8 pointer-coarse:min-h-10 items-center gap-2 rounded-md px-2.5 text-sm text-slate-700 hover:bg-slate-100 aria-[current=page]:bg-brand-50 aria-[current=page]:font-semibold aria-[current=page]:text-brand-700';

type Entry = { href: string; label: string; icon: string | null; group: string | null };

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
  // Room for icons only if anything has one, so the labels line up.
  const icons = [...meta.resources, ...meta.pages].some((e) => e.icon);
  const icon = (of?: string | null) =>
    icons && <span aria-hidden="true" className="w-4 shrink-0 text-center">{of}</span>;
  return (
    <nav className="flex flex-col gap-3">
      {meta.dashboard && (
        <a href={href()} aria-current={here(href())} className={link}>
          {icon()}
          {t('app.dashboard')}
        </a>
      )}
      {grouped(meta).map(([key, { heading, members }]) => (
        <div key={key} className="flex flex-col gap-0.5">
          <p className="px-2.5 pb-0.5 text-xs font-medium text-slate-500">{heading}</p>
          {members.map((e) => (
            <a key={e.href} href={e.href} aria-current={here(e.href)} className={link}>
              {icon(e.icon)}
              {e.label}
            </a>
          ))}
        </div>
      ))}
    </nav>
  );
}
