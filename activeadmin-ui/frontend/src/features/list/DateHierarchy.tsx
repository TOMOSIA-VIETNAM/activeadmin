import { useEffect, useState } from 'react';
import { endpoint, request, type Resource } from '../../api/api';
import { locale, t } from '../../lib/i18n';
import { nameOf, trail } from './hierarchy';

export type Offered = { field: string; date: string; level: 'year' | 'month' | 'day' | 'none'; items: { value: string; count: number }[] };

type Props = {
  resource: Resource;
  /** The date the list is narrowed to: `2026`, `2026-03`, `2026-03-15`, or none. */
  date: string;
  /** The rest of what narrows the list, as parameters, so the bar offers what's still there. */
  others: string;
  /** Changes when the list is loaded again. */
  version: unknown;
  onPick: (date: string) => void;
  onError: (e: unknown) => void;
};

/** Narrow a list to a year, then a month, then a day: only those with records, and how many. */
export default function DateHierarchy({ resource, date, others, version, onPick, onError }: Props) {
  const [offered, setOffered] = useState<Offered>();

  useEffect(() => {
    let stale = false;
    const asked = new URLSearchParams(others);
    if (date) asked.set('date', date);
    request<Offered>(`${endpoint(resource)}/date_hierarchy?${asked}`)
      .then((found) => !stale && setOffered(found))
      .catch((e) => !stale && onError(e));
    return () => {
      stale = true;
    };
  }, [date, others, version]);

  const button = 'rounded px-2 py-0.5 hover:bg-slate-100';
  return (
    <nav aria-label={t('hierarchy.label')} className="flex flex-wrap items-center gap-x-1 gap-y-1 border-b border-slate-200 px-3 py-2 text-sm">
      <button type="button" className={`${button} ${date ? 'text-brand-600' : 'font-semibold'}`} aria-current={date ? undefined : 'true'} onClick={() => onPick('')}>
        {t('hierarchy.all')}
      </button>
      {trail(date).map((value, at, all) => (
        <span key={value} className="flex items-center gap-1">
          <span aria-hidden className="text-slate-400">›</span>
          <button
            type="button"
            className={`${button} ${at === all.length - 1 ? 'font-semibold' : 'text-brand-600'}`}
            aria-current={at === all.length - 1 ? 'true' : undefined}
            onClick={() => onPick(value)}
          >
            {nameOf(value, locale())}
          </button>
        </span>
      ))}
      {offered && offered.items.length > 0 && (
        <>
          <span aria-hidden className="text-slate-400">›</span>
          {offered.items.map((item) => (
            <button key={item.value} type="button" className={`${button} text-brand-600`} onClick={() => onPick(item.value)}>
              {nameOf(item.value, locale())} <span className="text-slate-500">({item.count})</span>
            </button>
          ))}
        </>
      )}
    </nav>
  );
}
