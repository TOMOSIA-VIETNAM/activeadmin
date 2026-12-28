export function dateAt(year: number, month: number, day: number): Date {
  const date = new Date(0);
  date.setUTCFullYear(year, month, day);
  return date;
}

export function monthOf(text: string): Date {
  const found = /^(\d{4})-(\d{2})-/.exec(text);
  if (found) return dateAt(Number(found[1]), Number(found[2]) - 1, 1);
  const now = new Date();
  return dateAt(now.getUTCFullYear(), now.getUTCMonth(), 1);
}

export const isoDay = (day: Date): string => day.toISOString().slice(0, 10);

export function daysIn(month: Date, first: number): (Date | null)[] {
  const start = (month.getUTCDay() - first + 7) % 7;
  const year = month.getUTCFullYear();
  const at = month.getUTCMonth();
  const count = dateAt(year, at + 1, 0).getUTCDate();
  return [
    ...Array.from({ length: start }, () => null),
    ...Array.from({ length: count }, (_, index) => dateAt(year, at, index + 1)),
  ];
}

export const limitDate = (value: string | null | undefined): string | undefined =>
  value === 'today' ? isoDay(new Date()) : value ?? undefined;
