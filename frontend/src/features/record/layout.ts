// Where a field sits in its card: how many of the six columns it takes, and
// whether its label is above it or beside it.

import type { Field } from '../../api/api';

/** Whole class names, so that Tailwind finds them. */
const SPANS = {
  full: 'sm:col-span-6',
  two_thirds: 'sm:col-span-4',
  half: 'sm:col-span-3',
  third: 'sm:col-span-2',
} as const;

/** The columns a field takes, from the sm breakpoint up; on a narrow screen it takes the row. */
export const spanOf = (field: Pick<Field, 'width'>) => SPANS[field.width ?? 'full'];

/** How many of the six columns a field takes. */
export const columnsOf = (field: Pick<Field, 'width'>) => ({ full: 6, two_thirds: 4, half: 3, third: 2 })[field.width ?? 'full'];

/** Narrower than a row leaves no room beside it, so the label goes above. */
export const isStacked = (field: Pick<Field, 'width' | 'stacked'>) => Boolean(field.stacked) || (field.width ?? 'full') !== 'full';

/** Neighbours in the same card, in the order they're declared; those in none share a card too. */
export function byCard<F extends Pick<Field, 'card'>>(fields: readonly F[]) {
  const cards: { card?: number; fields: F[] }[] = [];
  for (const field of fields) {
    const last = cards.at(-1);
    if (last && last.card === field.card) last.fields.push(field);
    else cards.push({ card: field.card, fields: [field] });
  }
  return cards;
}

/** The label and what it labels, beside each other or one above the other. */
export const rowClass = (stacked: boolean) =>
  stacked ? 'space-y-1 px-4 py-2' : 'gap-4 px-4 py-2 sm:grid sm:grid-cols-[12rem_minmax(0,1fr)]';
