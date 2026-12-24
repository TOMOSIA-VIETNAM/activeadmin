import { createContext, useContext } from 'react';
import type { BreadcrumbLink } from '../api/api';
import { t } from '../lib/i18n';
import { href } from '../app/route';

export const BreadcrumbStart = createContext<BreadcrumbLink[] | null>(null);

/** An ordered list of links followed by the current page. */
export default function Crumbs({ links = [], current }: { links?: BreadcrumbLink[]; current: string }) {
  const start = useContext(BreadcrumbStart) ?? [{ label: t('breadcrumb.home'), href: href() }];
  return (
    <nav aria-label={t('breadcrumb.navigation')} className="mb-1 text-sm">
      <ol className="flex flex-wrap items-center gap-x-2 gap-y-1 wrap-anywhere">
        {[...start, ...links].map((crumb, i) => (
          <li className="flex min-w-0 items-center gap-2" key={i}>
            <a href={crumb.href} className="text-slate-600 hover:text-brand-600 hover:underline">{crumb.label}</a>
            <span aria-hidden="true" className="text-slate-400">›</span>
          </li>
        ))}
        <li aria-current="page" className="text-slate-700">{current}</li>
      </ol>
    </nav>
  );
}
