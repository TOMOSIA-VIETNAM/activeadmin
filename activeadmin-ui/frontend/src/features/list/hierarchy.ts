// The date bar above a list: all dates, then a year, a month, a day.

/** The `date` a list is narrowed to, as what to click to go back up to each part: `2026`, `2026-03`. */
export function trail(date: string): string[] {
  const parts = date.split('-').filter(Boolean).slice(0, 3);
  return parts.map((_, at) => parts.slice(0, at + 1).join('-'));
}

/** What to call the last part of `value` (`2026`, `2026-03` or `2026-03-15`) in `language`. */
export function nameOf(value: string, language: string): string {
  const [year, month, day] = value.split('-');
  if (day !== undefined) return String(Number(day));
  if (month !== undefined) {
    // Noon, so no time zone moves it into another month.
    return new Date(Date.UTC(Number(year), Number(month) - 1, 15, 12)).toLocaleDateString(language, { month: 'long', timeZone: 'UTC' });
  }
  return year;
}
