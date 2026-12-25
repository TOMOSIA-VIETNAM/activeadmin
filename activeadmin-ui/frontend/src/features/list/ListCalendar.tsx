import { useEffect, useEffectEvent, useState } from 'react';
import FullCalendar, { type EventInput } from '@fullcalendar/react';
import dayGrid from '@fullcalendar/react/daygrid';
import timeGrid from '@fullcalendar/react/timegrid';
import classic from '@fullcalendar/react/themes/classic';
import ar from '@fullcalendar/react/locales/ar';
import he from '@fullcalendar/react/locales/he';
import vi from '@fullcalendar/react/locales/vi';
import '@fullcalendar/react/skeleton.css';
import '@fullcalendar/react/themes/classic/theme.css';
import '@fullcalendar/react/themes/classic/palette.css';
import { ApiError, endpoint, request, type Resource, type Tone } from '../../api/api';
import { href } from '../../app/route';
import { locale, rtl, t } from '../../lib/i18n';
import './list-calendar.css';
import ListSkeleton from './ListSkeleton';
import { segment } from '../../lib/ids.ts';

type Event = {
  resource?: string;
  id: string;
  title: string;
  start: string;
  end: string | null;
  all_day: boolean;
  tone: Tone | null;
};

export type Result = { events: Event[]; more: boolean };
const plugins = [dayGrid, timeGrid, classic];
const locales = [ar, he, vi];
const colors: Record<Tone, string> = {
  neutral: 'var(--color-slate-100)',
  info: 'var(--color-sky-200)',
  success: 'var(--color-emerald-200)',
  warning: 'var(--color-amber-300)',
  danger: 'var(--color-rose-200)',
};

export default function ListCalendar({ resource, filters, version, hidden, onError }: {
  resource: Resource;
  filters: string;
  version: number;
  hidden: ReadonlySet<string>;
  onError: (error: unknown) => void;
}) {
  const [range, setRange] = useState<{ start: string; end: string }>();
  const [answer, setAnswer] = useState<{ url: string; result?: Result }>();
  const params = new URLSearchParams(filters);
  for (const key of ['page', 'per_page', 'sort', 'dir']) params.delete(key);
  if (range) {
    params.set('start', range.start);
    params.set('end', range.end);
  }
  const url = range && `${endpoint(resource)}/calendar?${params}`;
  const report = useEffectEvent(onError);
  useEffect(() => {
    if (!url) return;
    const controller = new AbortController();
    request<Result>(url, 'GET', undefined, { signal: controller.signal }).then(
      (result) => {
        if (!controller.signal.aborted) setAnswer({ url, result });
      },
      (error: unknown) => {
        if (controller.signal.aborted) return;
        setAnswer({ url });
        if (error instanceof ApiError && error.status === 401) report(error);
      },
    );
    return () => controller.abort();
  }, [url, version]);

  const current = answer?.url === url ? answer : undefined;
  const events: EventInput[] = (current?.result?.events ?? []).filter(({ id }) => !hidden.has(id))
    .map(({ id, title, start, end, all_day, tone, resource: target }) => ({
      id, title, start, end: end ?? undefined, allDay: all_day,
      url: href(`${target ?? resource.name}/${segment(id)}`),
      color: tone ? colors[tone] : undefined,
    }));

  return (
    <section aria-label={t('calendar_view.title')} className="p-3">
      <FullCalendar
        plugins={plugins}
        locales={locales}
        locale={locale()}
        direction={rtl() ? 'rtl' : 'ltr'}
        timeZone="UTC"
        initialView="dayGridMonth"
        headerToolbar={{ start: 'title', center: 'dayGridMonth,timeGridWeek', end: 'prev,today,next' }}
        scopeClass="activeadmin-calendar-theme"
        toolbarClass="flex-wrap"
        buttonDisplay="text"
        buttons={{
          prev: { text: t('calendar_view.previous') },
          next: { text: t('calendar_view.next') },
          today: { text: t('calendar_view.today') },
          timeGridWeek: { text: t('calendar_view.week') },
          dayGridMonth: { text: t('calendar_view.month') },
        }}
        allDayText={t('calendar_view.all_day')}
        closeHint={t('calendar_view.close')}
        moreLinkText={(count) => t('calendar_view.more_events', { count })}
        displayEventEnd={false}
        dayMaxEvents={3}
        eventMaxStack={3}
        height={620}
        events={events}
        datesSet={({ startStr, endStr }) => setRange({ start: startStr.slice(0, 10), end: endStr.slice(0, 10) })}

      />
      <p className="mt-3 text-xs text-slate-600">{t('calendar_view.utc')}</p>
      {!current ? <ListSkeleton cards />
        : !current.result ? <p role="alert" className="mt-2 text-sm text-rose-700">{t('calendar_view.failed')}</p>
        : current.result.more ? <p role="status" className="mt-2 text-sm">{t('calendar_view.limit')}</p>
        : events.length === 0 ? <p role="status" className="mt-2 text-sm">{t('calendar_view.empty')}</p> : null}
    </section>
  );
}
