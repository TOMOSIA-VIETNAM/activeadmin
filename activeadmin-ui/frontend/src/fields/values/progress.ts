// How far along a bar is, for a number that fills up to `full`.

import type { Step } from '../../api/api';

/** The share of `full` that `value` is, from 0 to 100; a value past either end is held to it. */
export function percent(value: number, full: number): number {
  if (!Number.isFinite(value) || !(full > 0)) return 0;
  return Math.min(100, Math.max(0, (value / full) * 100));
}

/** The last step `value` has reached, if any; steps come in order. */
export function reached(value: number, steps: Step[] = []): Step | undefined {
  return steps.filter((s) => value >= s.at).at(-1);
}

/** How far one move of a slider goes: the field's own step, else a hundredth of the bar, never less than 1. */
export const sliderStep = (full: number, step?: number) => step ?? Math.max(1, Math.round(full / 100));
