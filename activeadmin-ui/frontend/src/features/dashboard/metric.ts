import { isBig, showNumber } from '../../lib/numbers.ts';
import type { MetricDisplay } from '../../api/api.ts';

export function formatMetric(value: unknown, locale: string, display?: MetricDisplay): string {
  if (value == null) return '—';
  const format = display?.format;
  let options: Intl.NumberFormatOptions | undefined;
  if (format?.style === 'decimal') {
    options = { minimumFractionDigits: format.digits, maximumFractionDigits: format.digits };
  } else if (format?.style === 'compact') {
    options = { notation: 'compact' };
  }
  const text = typeof value === 'number' || isBig(value) ? showNumber(value, locale, options) : String(value);
  return `${display?.prefix ?? ''}${text}${display?.suffix ?? ''}`;
}

export function formatMetricChange(change: number, locale: string): string {
  return change.toLocaleString(locale, {
    style: 'percent',
    signDisplay: 'exceptZero',
    maximumFractionDigits: 2,
  });
}
