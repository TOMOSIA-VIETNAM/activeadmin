import { isBig, showNumber } from '../../lib/numbers';
import { apiPath } from '../../lib/panelPath';
import PageTitle from '../../components/PageTitle';
import Skeleton from '../../components/Skeleton';
import { type CSSProperties, lazy, Suspense, useEffect, useState } from 'react';
import { type Bar, type Card, type MetricDisplay, type NoticeContent, type Resource, request } from '../../api/api';
import useStandaloneAction from '../actions/useStandaloneAction';
import RecentActions from './RecentActions';
import CustomCard from './CustomCard';
import { RecordList, RecordTable } from './RecordCards';
import { formatMetric, formatMetricChange } from './metric';
import { useDashboardCard } from './useDashboardCard';
import { locale, t } from '../../lib/i18n';

const ChartCard = lazy(() => import('./ChartCard'));

const format = (value: unknown) => (typeof value === 'number' || isBig(value) ? showNumber(value, locale()) : String(value ?? '—'));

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

type ErrorHandler = (e: unknown) => void;

/** A card that is only a number needs a line, not a tile, above a list. */
function CardFigure({ card, onError, cardBase }: { card: Card; onError?: ErrorHandler; cardBase?: string }) {
  const { tile, shown } = useDashboardCard(card, onError, cardBase);
  const { data, label } = shown;
  return (
    <section ref={tile} aria-label={label} className="card flex min-w-0 items-baseline gap-2 px-3 py-1.5">
      <h2 className="text-sm text-slate-500">{label}</h2>
      {data && 'value' in data && (
        <p className="break-words font-semibold tabular-nums">{formatMetric(data.value, locale(), data.display)}</p>
      )}
    </section>
  );
}

function isFigure({ data, size, wide, refresh_button, ranges, display_header, error, pending }: Card) {
  return !!data && 'value' in data && !data.display?.trend && !size && !wide && !refresh_button &&
    !ranges?.length && display_header !== false && !error && !pending;
}

function CardTile({ card, resources, grouped, onError, cardBase, pageRange, reloads }: { card: Card; resources: Resource[]; grouped?: boolean; onError?: ErrorHandler; cardBase?: string; pageRange?: string; reloads?: number }) {
  // A card with a range and no choices of its own follows the dashboard's picker.
  const follows = card.range !== undefined && !card.ranges?.length;
  const { tile, shown, range, busy, reload } = useDashboardCard(card, onError, cardBase, follows ? pageRange : undefined, reloads);
  const Heading = grouped ? 'h3' : 'h2';
  const { data, label, size } = shown;
  const chart = data && 'chart' in data ? data : undefined;
  const cols = size?.cols ?? ((data && !('value' in data)) || shown.wide ? 2 : 1);
  const rows = size?.rows ?? 1;
  const style = {
    '--card-cols': cols,
    '--card-cols-medium': Math.min(cols, 2),
    '--card-rows': rows,
  } as CSSProperties;
  const controls = (card.refresh_button || !!card.ranges?.length) && (
    <div className="flex flex-wrap items-center gap-2">
      {!!card.ranges?.length && (
        <select
          className="min-w-0 max-w-full rounded border border-slate-300 bg-white px-2 py-1 text-sm"
          aria-label={t('dashboard.card_range', { label })}
          value={range}
          disabled={busy}
          onChange={(event) => reload(event.target.value, false)}
        >
          {card.ranges.map((option) => <option key={option.key} value={option.key}>{option.label}</option>)}
        </select>
      )}
      {card.refresh_button && (
        <button type="button" className="btn px-2 py-1 text-xs" disabled={busy} aria-label={t('dashboard.refresh_labeled', { label })} onClick={() => reload(range, true)}>
          {t('dashboard.refresh_card')}
        </button>
      )}
    </div>
  );
  const controlsBelow = data && 'value' in data;
  return (
    <section
      ref={tile}
      aria-label={label}
      aria-busy={busy || shown.pending}
      style={style}
      className={`card min-w-0 p-4 sm:col-span-[var(--card-cols-medium)] lg:col-span-[var(--card-cols)] sm:row-span-[var(--card-rows)] ${rows > 1 ? 'sm:self-stretch' : ''} ${chart ? 'dashboard-chart' : ''}`}
    >
      {(card.display_header !== false || (controls && !controlsBelow)) && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          {card.display_header !== false && <Heading className={`min-w-0 text-sm font-medium ${chart ? '' : 'text-slate-500'}`}>{label}</Heading>}
          {controls && !controlsBelow && <div className="ms-auto">{controls}</div>}
        </div>
      )}
      {shown.pending && <Skeleton lines={chart || cols > 1 ? 4 : 2} className="mt-3" />}
      {shown.error && <p role="alert" className="mt-2 text-sm text-red-600">{shown.error}</p>}
      {data && 'value' in data && <Metric value={data.value} display={data.display} />}
      {controls && controlsBelow && <div className="mt-3">{controls}</div>}
      {data && 'custom' in data && <CustomCard data={data.custom} label={label} range={range} />}
      {data && 'bars' in data && <Bars bars={data.bars} />}
      {data && 'recent_actions' in data && <RecentActions items={data.recent_actions} empty={data.empty} />}
      {data && 'table' in data && <RecordTable label={label} table={data.table} />}
      {data && 'list' in data && <RecordList label={label} list={data.list} resources={resources} />}
      {chart && (
        <Suspense fallback={<Skeleton lines={4} className="mt-3 h-56 sm:h-64" />}>
          <ChartCard chart={chart.chart} colors={chart.colors} empty={chart.empty} label={label} />
        </Suspense>
      )}
    </section>
  );
}

function CardGrid({ cards, resources, grouped, onError, cardBase, pageRange, reloads }: { cards: Card[]; resources: Resource[]; grouped?: boolean; onError?: ErrorHandler; cardBase?: string; pageRange?: string; reloads?: number }) {
  const hasTallCard = cards.some(({ size }) => (size?.rows ?? 1) > 1);
  return (
    <div className={`grid items-start gap-3 sm:grid-cols-2 lg:grid-cols-4 ${hasTallCard ? 'sm:auto-rows-[minmax(3rem,auto)]' : ''}`}>
      {cards.map((card) => <CardTile key={card.key} card={card} resources={resources} grouped={grouped} onError={onError} cardBase={cardBase} pageRange={pageRange} reloads={reloads} />)}
    </div>
  );
}

export function ResourceCards({ cards, compact }: { cards?: Card[]; compact?: boolean }) {
  if (compact && cards?.length && cards.every(isFigure)) {
    return (
      <section className="mb-3 flex flex-wrap gap-2" aria-label={t('dashboard.resource_cards')}>
        {cards.map((card) => <CardFigure key={card.key} card={card} />)}
      </section>
    );
  }
  return cards?.length ? (
    <section className="mb-4" aria-label={t('dashboard.resource_cards')}>
      <CardGrid cards={cards} resources={[]} />
    </section>
  ) : null;
}

type Control =
  | { kind: 'refresh' }
  | { kind: 'action'; resource: string; key: string }
  | { kind: 'link'; label: string; href: string };

export type Loaded = { cards: Card[]; ranges?: Card['ranges']; range?: string; controls?: Control[]; reloads?: boolean };

export default function Dashboard({ resources, onError, onDone = () => {}, title, description, cardsPath = apiPath('dashboard') }: {
  resources: Resource[];
  onError: (e: unknown) => void;
  /** What an action run from the heading said. */
  onDone?: (message: NoticeContent) => void;
  /** The heading. The front page uses the word for a dashboard. */
  title?: string;
  description?: string | null;
  /** Where this dashboard's cards are loaded from. */
  cardsPath?: string;
}) {
  const [page, setPage] = useState<Loaded>();
  const [range, setRange] = useState<string>();
  const [reloads, setReloads] = useState(0);
  const reload = () => setReloads((n) => n + 1);
  const action = useStandaloneAction(resources, onError, onDone, page?.reloads ? reload : undefined);
  const cards = page?.cards;
  const heading = title ?? t('app.dashboard');

  useEffect(() => {
    const asked = new URLSearchParams(location.search).get('range');
    request<Loaded>(
      asked ? `${cardsPath}?${new URLSearchParams({ range: asked })}` : cardsPath,
    )
      .then((d) => {
        setPage(d);
        setRange(d.range);
      })
      .catch(onError);
  }, [cardsPath]);

  function pick(next: string) {
    const url = new URL(location.href);
    url.searchParams.set('range', next);
    history.replaceState(history.state, '', url);
    setRange(next);
  }

  const groups: Card[][] = [[]];
  for (const card of cards ?? []) {
    if (card.divider) groups.push([]);
    groups[groups.length - 1].push(card);
  }

  return (
    <>
      <PageTitle text={heading} />
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h1 className="min-w-0 text-xl font-semibold">{heading}</h1>
        {(!!page?.ranges?.length || !!page?.controls?.length) && (
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            {!!page.ranges?.length && (
              <select
                className="min-w-0 max-w-full rounded border border-slate-300 bg-white px-2 py-1 text-sm"
                aria-label={t('dashboard.range')}
                value={range}
                onChange={(event) => pick(event.target.value)}
              >
                {page.ranges.map((option) => <option key={option.key} value={option.key}>{option.label}</option>)}
              </select>
            )}
            {page.controls?.map((control, i) => {
              if (control.kind === 'refresh') {
                return <button key={i} type="button" className="btn" onClick={reload}>{t('dashboard.refresh_all')}</button>;
              }
              if (control.kind === 'link') {
                return <a key={i} className="btn" href={control.href}>{control.label}</a>;
              }
              const found = resources.find((r) => r.name === control.resource)?.actions.find((a) => a.key === control.key);
              return found && (
                <button key={i} type="button" className="btn" disabled={action.running} onClick={() => action.choose(control.resource, control.key)}>
                  {found.label}
                </button>
              );
            })}
          </div>
        )}
      </div>
      {action.form}
      {description && <p className="mb-3 text-slate-600">{description}</p>}
      {!cards && (
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {Array.from({ length: 4 }, (_, i) => <div key={i} className="card p-4"><Skeleton lines={2} /></div>)}
        </div>
      )}
      {cards?.length === 0 && <p className="text-slate-500">{t('dashboard.no_cards')}</p>}
      {groups.filter((group) => group.length > 0).map((group) => {
        const { key, divider } = group[0];
        return divider ? (
          <section key={key} className="mt-5">
            <h2 className="mb-3 border-b border-slate-200 pb-2 text-base font-semibold">{divider}</h2>
            <CardGrid cards={group} resources={resources} grouped onError={onError} cardBase={cardsPath} pageRange={range} reloads={reloads} />
          </section>
        ) : <CardGrid key={key} cards={group} resources={resources} onError={onError} cardBase={cardsPath} pageRange={range} reloads={reloads} />;
      })}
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
