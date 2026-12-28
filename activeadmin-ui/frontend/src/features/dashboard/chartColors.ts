// Which color each slice or series of a chart is drawn in.

import type { Tone } from '../../api/api';

/** A few shades each, for when several labels share a tone. */
const SHADES: Record<Tone, string[]> = {
  neutral: ['#94a3b8', '#64748b', '#cbd5e1'],
  info: ['#0ea5e9', '#7dd3fc', '#0369a1'],
  success: ['#10b981', '#6ee7b7', '#047857'],
  warning: ['#f59e0b', '#fcd34d', '#b45309'],
  danger: ['#f43f5e', '#fda4af', '#be123c'],
};

/** A label with a tone takes that tone's next shade; the rest take the palette by position. */
export function chartColors(labels: string[], tones: Record<string, Tone> | undefined, palette: string[]): string[] {
  const used: Partial<Record<Tone, number>> = {};
  return labels.map((label, i) => {
    const tone = tones && Object.hasOwn(tones, label) ? tones[label] : undefined;
    if (!tone) return palette[i % palette.length];
    const at = used[tone] ?? 0;
    used[tone] = at + 1;
    return SHADES[tone][at % SHADES[tone].length];
  });
}
