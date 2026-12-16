// The color of the label a choice is shown in.

import type { Field, Tone } from '../../api/api';

export const TONES: Record<Tone, string> = {
  neutral: 'bg-slate-100 text-slate-700 ring-slate-200',
  info: 'bg-sky-50 text-sky-800 ring-sky-200',
  success: 'bg-emerald-50 text-emerald-800 ring-emerald-200',
  warning: 'bg-amber-50 text-amber-800 ring-amber-200',
  danger: 'bg-rose-50 text-rose-800 ring-rose-200',
};

const BARS: Record<Tone, string> = {
  neutral: 'bg-slate-500',
  info: 'bg-sky-500',
  success: 'bg-emerald-500',
  warning: 'bg-amber-500',
  danger: 'bg-rose-500',
};

/** What a bar is filled with: the app's color if it gave one, else the panel's. */
export const barColor = (tone?: Tone) => (tone ? BARS[tone] : 'bg-brand-500');

/** By a choice's place among the options, when the app gave no colors. */
const IN_TURN = [
  TONES.neutral,
  'bg-brand-50 text-brand-700 ring-brand-200',
  TONES.warning,
  TONES.info,
  'bg-violet-50 text-violet-800 ring-violet-200',
  TONES.danger,
];

export function pill(field: Pick<Field, 'options' | 'tones'>, value: string): string {
  if (field.tones) return TONES[field.tones[value] ?? 'neutral'];
  const at = field.options.findIndex((o) => o.value === value);
  return IN_TURN[Math.max(at, 0) % IN_TURN.length];
}
