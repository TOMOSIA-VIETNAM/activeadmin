// Moments are kept in UTC, and read and typed in the browser's time zone.

const ZONE = /(Z|[+-]\d\d:?\d\d)$/i;

/** The moment a stored value names. A column without a time zone holds UTC. */
export const instantOf = (value: string) => new Date(ZONE.test(value) ? value : `${value}Z`);

const two = (n: number) => String(n).padStart(2, '0');

/** A stored value as `<input type="datetime-local">` takes it. */
export function toInput(value: string): string {
  const at = instantOf(value);
  if (Number.isNaN(at.getTime())) return '';
  // Four digits also while the year is still being typed.
  const day = `${String(at.getFullYear()).padStart(4, '0')}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  const seconds = at.getSeconds() ? `:${two(at.getSeconds())}` : '';
  return `${day}T${two(at.getHours())}:${two(at.getMinutes())}${seconds}`;
}

/** What was typed, as the moment to store. */
export function fromInput(local: string): string {
  const at = new Date(local);
  return Number.isNaN(at.getTime()) ? local : at.toISOString();
}

/** The browser's time zone, to say beside a box that's typed in it. */
export const zone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
