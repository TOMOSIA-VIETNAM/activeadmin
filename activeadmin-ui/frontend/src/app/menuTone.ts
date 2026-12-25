import type { Tone } from '../api/api';

/** The icon's tone. The label beside it stays the usual color. */
export const ICON_TONE: Record<Tone, string> = {
  neutral: 'text-slate-500',
  info: 'text-sky-700',
  success: 'text-emerald-700',
  warning: 'text-amber-700',
  danger: 'text-rose-700',
};
