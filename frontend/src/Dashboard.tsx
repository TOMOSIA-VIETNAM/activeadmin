import PageTitle from './components/PageTitle';
import { lazy, Suspense, useEffect, useState } from 'react';
import { type Bar, type Card, type MetricDisplay, type Resource, request } from './api';
import { RecordList, RecordTable } from './dashboard/RecordCards';
import { formatMetric, formatMetricChange } from './dashboard/metric';
import { locale, t } from './i18n';

const ChartCard = lazy(() => import('./dashboard/ChartCard'));

const format = (value: unknown) => (typeof value === 'number' ? value.toLocaleString(locale()) : String(value ?? '—'));

/** One series, so one colour and no legend; each bar carries its number. */
function Bars({ bars }: { bars: Bar[] }) {
  const largest = Math.max(...bars.map((b) => b.value), 0);
  if (bars.length === 0) return <p className="mt-2 text-sm text-slate-400">{t('list.empty')}</p>;
  return (
    <ul className="mt-3 space-y-2 text-sm">
      {bars.map((b, i) => (
        <li key={i} title={`${b.label}: ${format(b.value)}`} className="grid grid-cols-[7rem_1fr_auto] items-center gap-3 rounded hover:bg-slate-50">
          <span className="truncate text-slate-500">{b.label}</span>
          <span className="h-2 overflow-hidden rounded-full bg-slate-100">
            <span
              className="block h-full rounded-full bg-brand-500"
              style={{ width: `${largest > 0 ? (Math.max(b.value, 0) / largest) * 100 : 0}%` }}
            />
          </span>
          <span className="tabular-nums text-slate-700">{format(b.value)}</span>
        </li>
      ))}
    </ul>
  );
}

export default function Dashboard({ resources, onError }: { resources: Resource[]; onError: (e: unknown) => void }) {
  const [cards, setCards] = useState<Card[]>();

  useEffect(() => {
    request<{ cards: Card[] }>('/admin/api/dashboard')
      .then((d) => setCards(d.cards))
      .catch(onError);
  }, []);

  return (
    <>
      <PageTitle text={t('app.dashboard')} />
      <h1 className="mb-3 text-xl font-semibold">{t('app.dashboard')}</h1>
      {!cards && <p className="text-slate-500">{t('app.loading')}</p>}
      <div className="grid items-start gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {cards?.map((c) => {
          const data = c.data;
          const chart = data && 'chart' in data ? data : undefined;
          return (
            <section key={c.key} className={`card min-w-0 p-4 ${data && !('value' in data) ? 'sm:col-span-2' : ''} ${chart ? 'dashboard-chart' : ''}`}>
              <h2 className={`text-sm font-medium ${chart ? '' : 'text-slate-500'}`}>{c.label}</h2>
              {c.error && <p role="alert" className="mt-2 text-sm text-red-600">{c.error}</p>}
              {data && 'value' in data && (
                <Metric value={data.value} display={data.display} />
              )}
              {data && 'bars' in data && <Bars bars={data.bars} />}
              {data && 'table' in data && <RecordTable label={c.label} table={data.table} />}
              {data && 'list' in data && <RecordList label={c.label} list={data.list} resources={resources} />}
              {chart && (
                <Suspense fallback={<p className="mt-2 text-sm">{t('app.loading')}</p>}>
                  <ChartCard chart={chart.chart} empty={chart.empty} label={c.label} />
                </Suspense>
              )}
            </section>
          );
        })}
      </div>
    </>
  );
}

function Metric({ value, display }: { value: unknown; display?: MetricDisplay }) {
  const trend = display?.trend;
  return (
    <>
      <p className="mt-1 break-words text-3xl font-semibold tracking-tight tabular-nums">
        {formatMetric(value, locale(), display)}
      </p>
      {trend && (
        <p className="mt-2 text-sm text-slate-600">
          {trend.change === null
            ? t('dashboard.metric_comparison_unavailable')
            : t('dashboard.metric_comparison', { change: formatMetricChange(trend.change, locale()) })}
        </p>
      )}
    </>
  );
}
