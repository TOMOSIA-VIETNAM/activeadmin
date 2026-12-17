import {
  ArcElement, BarController, BarElement, CategoryScale, Chart, DoughnutController,
  Filler, Legend, LinearScale, LineController, LineElement, PieController, PointElement, Tooltip,
} from 'chart.js';
import { useEffect, useRef } from 'react';
import type { Chart as CardChart, Tone } from '../../api/api';
import { chartColors } from './chartColors';
import { locale, t } from '../../lib/i18n';

Chart.register(
  ArcElement, BarController, BarElement, CategoryScale, DoughnutController,
  Filler, Legend, LinearScale, LineController, LineElement, PieController, PointElement, Tooltip,
);

type Palette = { colors: string[]; text: string; grid: string };

function readPalette(element: HTMLElement): Palette {
  const css = getComputedStyle(element);
  return {
    colors: Array.from({ length: 6 }, (_, i) => css.getPropertyValue(`--chart-series-${i + 1}`).trim()),
    text: css.color,
    grid: css.getPropertyValue('--chart-grid').trim(),
  };
}

function draw(canvas: HTMLCanvasElement, { kind, labels, series }: CardChart, { colors, text, grid }: Palette, tones?: Record<string, Tone>) {
  const circular = kind === 'pie' || kind === 'donut';
  const drawn = chartColors(circular ? labels : series.map(({ label }) => label), tones, colors);
  const color = (index: number) => drawn[index];
  const options = { color: text, locale: locale(), maintainAspectRatio: false, animation: false as const };
  if (kind === 'pie' || kind === 'donut') {
    return new Chart(canvas, {
      type: kind === 'pie' ? 'pie' : 'doughnut',
      data: { labels, datasets: [{ data: series[0].values, backgroundColor: labels.map((_, i) => color(i)) }] },
      options: {
        ...options,
        borderColor: grid,
        plugins: { legend: { position: 'bottom', labels: { color: text } } },
      },
    });
  }

  const lines = kind === 'line' || kind === 'area';
  const stacked = kind === 'stacked';
  return new Chart(canvas, {
    type: lines ? 'line' : 'bar',
    data: {
      labels,
      datasets: series.map(({ label, values }, i) => ({
        label,
        data: values,
        borderColor: color(i),
        backgroundColor: kind === 'area' ? `color-mix(in srgb, ${color(i)} 22%, transparent)` : color(i),
        borderDash: i < colors.length ? [] : [5, 3 + Math.floor(i / colors.length)],
        fill: kind === 'area' && 'origin',
      })),
    },
    options: {
      ...options,
      interaction: { mode: 'index', intersect: false },
      plugins: { legend: { position: 'bottom', labels: { color: text } } },
      scales: {
        x: { stacked, ticks: { color: text }, grid: { display: false } },
        y: { stacked, beginAtZero: kind !== 'line', ticks: { color: text }, grid: { color: grid } },
      },
    },
  });
}

export default function ChartCard({ chart, colors, label, empty }: { chart: CardChart; colors?: Record<string, Tone>; label: string; empty: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const language = locale();
  useEffect(() => {
    const element = canvas.current;
    if (!element || !element.getContext('2d')) return;
    const scheme = window.matchMedia('(prefers-color-scheme: dark)');
    let plot = draw(element, chart, readPalette(element), colors);

    function redraw() {
      if (!element) return;
      plot.destroy();
      plot = draw(element, chart, readPalette(element), colors);
    }

    scheme.addEventListener('change', redraw);
    return () => {
      scheme.removeEventListener('change', redraw);
      plot.destroy();
    };
  }, [chart, colors, language]);

  if (chart.labels.length === 0) return <p className="mt-2 text-sm">{empty}</p>;
  const circular = chart.kind === 'pie' || chart.kind === 'donut';
  const number = new Intl.NumberFormat(language, { maximumSignificantDigits: 16 });
  return (
    <>
      <div className="relative mt-3 h-56 sm:h-64">
        <canvas ref={canvas} aria-hidden="true" />
      </div>
      <details className="mt-2 text-sm">
        <summary className="cursor-pointer py-1">{t('dashboard.chart_data')}</summary>
        <div className="mt-1 overflow-x-auto">
          <table className="w-full text-left">
            <caption className="sr-only">{label}</caption>
            <thead>
              <tr>
                <th className="px-2 py-1" scope="col">{t('dashboard.chart_category')}</th>
                {chart.series.map((series, i) => (
                  <th className="px-2 py-1 text-right" key={i} scope="col">
                    {circular ? t('dashboard.chart_value') : series.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {chart.labels.map((category, i) => (
                <tr className="border-t border-[var(--chart-grid)]" key={category}>
                  <th className="px-2 py-1 font-normal" scope="row">{category}</th>
                  {chart.series.map(({ values }, j) => (
                    <td className="px-2 py-1 text-right tabular-nums" key={j}>
                      {values[i] === null ? '—' : number.format(values[i])}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </>
  );
}
