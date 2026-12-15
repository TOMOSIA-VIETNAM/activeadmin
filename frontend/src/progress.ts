// How far along a bar is, for a number that fills up to `full`.

/** The share of `full` that `value` is, from 0 to 100; a value past either end is held to it. */
export function percent(value: number, full: number): number {
  if (!Number.isFinite(value) || !(full > 0)) return 0;
  return Math.min(100, Math.max(0, (value / full) * 100));
}
