// Moments are kept in UTC, and read and typed in the app's time zone, or if it
// named none, the browser's.
import { display, instantIn, partsIn, write } from './display.ts';

const ZONE = /(Z|[+-]\d\d:?\d\d)$/i;

/** The moment a stored value names. A column without a time zone holds UTC. */
export const instantOf = (value: string) => new Date(ZONE.test(value) ? value : `${value}Z`);

const two = (n: number) => String(n).padStart(2, '0');

/** A stored value as `<input type="datetime-local">` takes it. */
export function toInput(value: string, zone = display().timezone): string {
  const at = instantOf(value);
  if (Number.isNaN(at.getTime())) return '';
  const p = partsIn(at, zone);
  // Four digits also while the year is still being typed.
  const day = `${String(p.year).padStart(4, '0')}-${two(p.month)}-${two(p.day)}`;
  const seconds = p.second ? `:${two(p.second)}` : '';
  return `${day}T${two(p.hour)}:${two(p.minute)}${seconds}`;
}

const LOCAL = /^(\d{4,})-(\d\d)-(\d\d)T(\d\d):(\d\d)(?::(\d\d)(?:\.(\d{1,3}))?)?$/;

/** What was typed, as the moment to store. */
export function fromInput(local: string, zone = display().timezone): string {
  const found = LOCAL.exec(local);
  if (!found) return local;
  const [year, month, day, hour, minute, second = '0', ms = '0'] = found.slice(1);
  const at = instantIn(
    { year: +year, month: +month, day: +day, hour: +hour, minute: +minute, second: +second },
    +ms.padEnd(3, '0'),
    zone,
  );
  return Number.isNaN(at.getTime()) ? local : at.toISOString();
}

/** The time zone times are typed in, to say beside a box that's typed in it. */
export const zone = () => display().timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone;

/** The time of day, as "10:42". */
export const timeText = (at: Date, locale: string) =>
  at.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit', timeZone: display().timezone ?? undefined });

/** A moment as the panel writes it; seconds would only widen a column. */
export function momentText(value: string, locale: string): string {
  const { timezone, date_time_format: format } = display();
  const at = instantOf(value);
  if (Number.isNaN(at.getTime())) return value;
  if (format) return write(format, partsIn(at, timezone));
  return at.toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short', timeZone: timezone ?? undefined });
}

/** A calendar day, such as `2026-01-31`, as the panel writes it. */
export function dayText(value: string, locale: string, format = display().date_format): string {
  const found = /^(\d{4})-(\d\d)-(\d\d)$/.exec(value);
  if (!found) return value;
  const [year, month, day] = found.slice(1).map(Number);
  if (format) return write(format, { year, month, day, hour: 0, minute: 0, second: 0 });
  // Without a time, `new Date` would read it as UTC and may show the day before.
  return new Date(year, month - 1, day).toLocaleDateString(locale);
}

/** The first or last instant of a day the user picked, in the zone times are typed in. */
export const edgeOfDay = (day: string, end: 'from' | 'to') =>
  fromInput(`${day}T${end === 'to' ? '23:59:59.999' : '00:00:00'}`);
