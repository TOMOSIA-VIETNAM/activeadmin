// How the app wants dates and times written, as the server describes it. Set
// once when the panel's description arrives.

export type Display = { timezone: string | null; date_format: string | null; date_time_format: string | null };

const NOTHING: Display = { timezone: null, date_format: null, date_time_format: null };

let current: Display = NOTHING;

export const setDisplay = (display: Display | undefined) => {
  current = display ?? NOTHING;
};

export const display = () => current;

export type Parts = { year: number; month: number; day: number; hour: number; minute: number; second: number };

const two = (n: number) => String(n).padStart(2, '0');

/** `format` (`%Y %y %m %d %e %H %M %S`, `%%`) filled in. The server writes the CSV the same way. */
export function write(format: string, at: Parts): string {
  return format.replace(/%(.)/g, (_, letter: string) => {
    switch (letter) {
      case 'Y':
        return String(at.year).padStart(4, '0');
      case 'y':
        return two(at.year % 100);
      case 'm':
        return two(at.month);
      case 'd':
        return two(at.day);
      case 'e':
        return String(at.day).padStart(2, ' ');
      case 'H':
        return two(at.hour);
      case 'M':
        return two(at.minute);
      case 'S':
        return two(at.second);
      default:
        return letter === '%' ? '%' : `%${letter}`;
    }
  });
}

/** The wall clock of `zone` (the browser's if none) at the instant `at`. */
export function partsIn(at: Date, zone: string | null): Parts {
  if (!zone) {
    return {
      year: at.getFullYear(),
      month: at.getMonth() + 1,
      day: at.getDate(),
      hour: at.getHours(),
      minute: at.getMinutes(),
      second: at.getSeconds(),
    };
  }
  const found: Record<string, number> = {};
  const format = new Intl.DateTimeFormat('en-US', {
    timeZone: zone,
    hourCycle: 'h23',
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    second: 'numeric',
  });
  for (const part of format.formatToParts(at)) found[part.type] = Number(part.value);
  return { year: found.year, month: found.month, day: found.day, hour: found.hour, minute: found.minute, second: found.second };
}

// `Date` reads the years 0 to 99 as 1900 to 1999, which would change a year that is half typed.
const asUtc = (p: Parts) => {
  const at = new Date(0);
  at.setUTCFullYear(p.year, p.month - 1, p.day);
  at.setUTCHours(p.hour, p.minute, p.second, 0);
  return at.getTime();
};

/** The instant at which the wall clock of `zone` read `local`. Around a clock change, the earlier one. */
export function instantIn(local: Parts, ms: number, zone: string | null): Date {
  if (!zone) {
    const at = new Date(0);
    at.setFullYear(local.year, local.month - 1, local.day);
    at.setHours(local.hour, local.minute, local.second, ms);
    return at;
  }
  const guess = asUtc(local);
  const offset = (t: number) => asUtc(partsIn(new Date(t), zone)) - Math.floor(t / 1000) * 1000;
  let at = guess - offset(guess);
  at = guess - offset(at);
  return new Date(at + ms);
}
