// A range picked with two handles: `[lowest, highest]`.

import type { FieldSlider } from '../../api/api';

/** The two ends a value holds, or the whole slider when it holds none. */
export function endsOf(value: unknown, slider: Pick<FieldSlider, 'min' | 'max'>): [number, number] {
  if (Array.isArray(value) && value.length === 2) {
    const [low, high] = value.map(Number);
    if (Number.isFinite(low) && Number.isFinite(high)) return [low, high];
  }
  return [slider.min, slider.max];
}

/** What a handle moved to leaves of the range: the other end is pushed along, never passed. */
export function moved(ends: [number, number], handle: 'low' | 'high', to: number): [number, number] {
  const [low, high] = ends;
  return handle === 'low' ? [to, Math.max(to, high)] : [Math.min(low, to), to];
}

/** `20 – 80`, as the list and the record's page show it. */
export const rangeText = (value: unknown): string =>
  Array.isArray(value) && value.length === 2 ? value.map((end) => Number(end).toLocaleString()).join(' – ') : '';
