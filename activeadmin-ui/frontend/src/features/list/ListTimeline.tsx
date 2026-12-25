import type { ReactNode } from 'react';
import { titleOf, type Resource, type Row } from '../../api/api';
import { href } from '../../app/route';
import { dayText, instantOf, zone } from '../../lib/datetime';
import { locale, t } from '../../lib/i18n';
import { timelineGroups } from './timeline';
import { segment } from '../../lib/ids.ts';

export default function ListTimeline({ resource, rows, empty }: {
  resource: Resource; rows: Row[]; empty: ReactNode;
}) {
  if (!rows.length) return <>{empty}</>;
  const column = resource.timeline!;
  const summary = resource.fields.find(field => field.kind === 'text' && field.on_index);
  const timezone = zone();
  const time = column.kind === 'datetime'
    ? new Intl.DateTimeFormat(locale(), { timeStyle: 'short', timeZone: timezone })
    : undefined;
  return (
    <div className="space-y-5 px-4 py-3">
      {[...timelineGroups(rows, column, timezone)].map(([day, events]) => (
        <section key={day}>
          <h2 className="mb-2 text-sm font-semibold text-slate-700">
            {day ? <time dateTime={day}>{dayText(day, locale())}</time> : t('timeline_view.undated')}
          </h2>
          <ol className="ms-1 space-y-2 border-s border-slate-200 ps-4">
            {events.map(row => {
              const label = titleOf(resource, row.id, row);
              const text = summary && !row._hidden?.includes(summary.key) ? row[summary.key] : undefined;
              const at = row[column.field];
              return (
                <li key={row.id} className="relative min-w-0 rounded-md bg-slate-50 px-3 py-2 text-sm">
                  <span aria-hidden className="absolute start-[-1.3rem] top-3 size-2 rounded-full bg-brand-500" />
                  <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                    <a className="font-medium text-brand-700 hover:underline wrap-anywhere"
                      href={href(`${row._record_resource ?? resource.name}/${segment(row.id)}`)}>{label}</a>
                    {day && time && typeof at === 'string' && (
                      <time dateTime={at} className="text-xs text-slate-600">{time.format(instantOf(at))}</time>
                    )}
                  </div>
                  {typeof text === 'string' && text !== label && <p className="truncate text-slate-600">{text}</p>}
                </li>
              );
            })}
          </ol>
        </section>
      ))}
    </div>
  );
}
