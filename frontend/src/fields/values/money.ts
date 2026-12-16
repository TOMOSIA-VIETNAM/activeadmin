// Amounts are whole numbers of a currency's smallest unit. People read and type
// them with a decimal point.

import type { Field } from '../../api/api';

/** The currency a `money` field is in for `record`, if it says. */
export const currencyOf = (field: Field, record?: Record<string, unknown>): string | undefined =>
  field.currency ?? (field.currency_in ? String(record?.[field.currency_in] ?? '') || undefined : undefined);

export const placesOf = (field: Field, currency: string) => field.decimals?.[currency] ?? 2;

/** `units` as typed: 1250 with two places is `12.50`. */
export function toMajor(units: number, places: number): string {
  const sign = units < 0 ? '-' : '';
  const digits = String(Math.abs(units)).padStart(places + 1, '0');
  if (places === 0) return sign + digits;
  return `${sign}${digits.slice(0, -places)}.${digits.slice(-places)}`;
}

/**
 * The smallest units in what was typed, or `undefined` if it isn't an amount.
 * Only `.` marks decimals: taking `,` for a thousands mark would turn a typed
 * `12,50` into a hundred times as much.
 */
export function toUnits(text: string, places: number): number | undefined {
  const parts = /^(-?)(\d+)(?:\.(\d*))?$/.exec(text.trim());
  if (!parts) return undefined;
  const [, sign, whole, fraction = ''] = parts;
  if (fraction.length > places) return undefined;
  const units = Number(whole + fraction.padEnd(places, '0'));
  return Number.isSafeInteger(units) ? (sign && units ? -units : units) : undefined;
}

/** An amount as the user's language writes money. */
export function showMoney(units: number, currency: string, places: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: 'currency',
    currency,
    minimumFractionDigits: places,
    maximumFractionDigits: places,
  }).format(units / 10 ** places);
}
