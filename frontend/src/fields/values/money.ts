// Amounts are whole numbers of a currency's smallest unit. People read and type
// them with a decimal point.

import type { Field } from '../../api/api';
import { isBig } from '../../lib/numbers.ts';

/** The currency a `money` field is in for `record`, if it says. */
export const currencyOf = (field: Field, record?: Record<string, unknown>): string | undefined =>
  field.currency ?? (field.currency_in ? String(record?.[field.currency_in] ?? '') || undefined : undefined);

export const placesOf = (field: Field, currency: string) => field.decimals?.[currency] ?? 2;

/** `units` as typed: 1250 with two places is `12.50`. */
export function toMajor(units: number | string, places: number): string {
  const written = String(units);
  const sign = written.startsWith('-') ? '-' : '';
  const digits = written.slice(sign.length).padStart(places + 1, '0');
  if (places === 0) return sign + digits;
  return `${sign}${digits.slice(0, -places)}.${digits.slice(-places)}`;
}

/**
 * The smallest units in what was typed, or `undefined` if it isn't an amount.
 * Only `.` marks decimals: taking `,` for a thousands mark would turn a typed
 * `12,50` into a hundred times as much. A big amount stays a string of digits.
 */
export function toUnits(text: string, places: number): number | string | undefined {
  const parts = /^(-?)(\d+)(?:\.(\d*))?$/.exec(text.trim());
  if (!parts) return undefined;
  const [, sign, whole, fraction = ''] = parts;
  if (fraction.length > places) return undefined;
  const digits = whole + fraction.padEnd(places, '0');
  const units = Number(digits);
  if (Number.isSafeInteger(units)) return sign && units ? -units : units;
  // The column is a signed 64-bit number.
  const exact = BigInt(sign + digits);
  return exact >= -(2n ** 63n) && exact < 2n ** 63n ? String(exact) : undefined;
}

/** An amount as the user's language writes money. */
export function showMoney(units: number | string, currency: string, places: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: 'currency',
    currency,
    minimumFractionDigits: places,
    maximumFractionDigits: places,
    // A decimal string is formatted exactly, though the types don't say so.
  }).format((isBig(units) ? toMajor(units, places) : Number(units) / 10 ** places) as number);
}
