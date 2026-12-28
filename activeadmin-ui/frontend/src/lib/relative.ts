// "3 days ago", in the language of the panel.

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** How `then` reads from `now`: the biggest unit it fills, counted whole. */
export function relativeTime(then: Date, now: Date, locale: string): string {
  const seconds = Math.trunc((then.getTime() - now.getTime()) / 1000);
  const ago = Math.abs(seconds);
  const [count, unit]: [number, Intl.RelativeTimeFormatUnit] =
    ago < MINUTE ? [0, 'second']
    : ago < HOUR ? [Math.trunc(seconds / MINUTE), 'minute']
    : ago < DAY ? [Math.trunc(seconds / HOUR), 'hour']
    : ago < 30 * DAY ? [Math.trunc(seconds / DAY), 'day']
    : ago < 365 * DAY ? [Math.trunc(seconds / (30 * DAY)), 'month']
    : [Math.trunc(seconds / (365 * DAY)), 'year'];
  // "now", "yesterday", "tomorrow" where the language has a word for it.
  return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(count, unit);
}
