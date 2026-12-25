// Times of day, as a `time` column holds them: `18:30:00`, perhaps with a
// fraction of a second.

const PARTS = /^(\d\d):(\d\d)(?::(\d\d))?/;

/** How a time reads in the user's language. Seconds show only when there are some. */
export function showTime(value: string, locale: string): string {
  const parts = PARTS.exec(value);
  if (!parts) return value;
  const [, hour, minute, second = '00'] = parts;
  // Any day will do: only the clock is written out.
  return new Date(2000, 0, 1, Number(hour), Number(minute), Number(second)).toLocaleTimeString(locale, {
    hour: '2-digit',
    minute: '2-digit',
    second: second === '00' ? undefined : '2-digit',
  });
}

/** A time as `<input type="time">` takes it: it shows nothing for a long fraction. */
export function inputTime(value: string): string {
  const parts = PARTS.exec(value);
  if (!parts) return value;
  const [, hour, minute, second = '00'] = parts;
  return second === '00' ? `${hour}:${minute}` : `${hour}:${minute}:${second}`;
}
