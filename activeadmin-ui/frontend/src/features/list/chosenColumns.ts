// The columns of a list a user chose to show, and in which order, kept in the
// browser by user and resource. The server doesn't know of it.

import type { Field, Resource } from '../../api/api';
import { recall, remember } from '../../lib/stored.ts';

/** What the user chose: the toggleable columns they hid, and the order of all. */
export type Chosen = { hidden: string[]; order: string[] };

let owner = '';
/** Who is signed in, so that two people on one browser keep their own choices. */
export const setColumnsOwner = (user: string | null | undefined) => {
  owner = user ?? '';
};

const key = (resource: string) => `columns_${owner}_${resource}`;

const words = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((word): word is string => typeof word === 'string') : [];

/** What was kept, if any, and nothing if it can't be read. */
export function recallChosen(resource: string, place?: Parameters<typeof recall>[1]): Chosen | undefined {
  try {
    const kept = JSON.parse(recall(key(resource), place) ?? 'null');
    return kept && typeof kept === 'object' ? { hidden: words(kept.hidden), order: words(kept.order) } : undefined;
  } catch {
    return undefined;
  }
}

/** Keep the choice, or with `undefined` go back to the resource's own. */
export const rememberChosen = (resource: string, chosen: Chosen | undefined, place?: Parameters<typeof remember>[2]) =>
  remember(key(resource), chosen ? JSON.stringify(chosen) : 'null', place);

type Options = Pick<Resource, 'reorderable_columns'>;

/** The columns the app hides until a user turns them on. */
const hiddenAtFirst = (columns: Field[]) => columns.filter((f) => f.hidden_by_default).map((f) => f.key);

/** The columns in the order they are to come in: the user's, then any they haven't placed. */
export function arranged(columns: Field[], chosen: Chosen | undefined, { reorderable }: { reorderable: boolean }): Field[] {
  if (!reorderable || !chosen?.order.length) return columns;
  const placed = chosen.order.flatMap((k) => columns.find((f) => f.key === k) ?? []);
  return [...placed, ...columns.filter((f) => !chosen.order.includes(f.key))];
}

/** The columns to draw: those not hidden, in the order chosen. */
export function shownColumns(columns: Field[], chosen: Chosen | undefined, options: Options): Field[] {
  const hidden = chosen ? chosen.hidden : hiddenAtFirst(columns);
  return arranged(columns, chosen, { reorderable: !!options.reorderable_columns }).filter(
    (f) => !(f.toggleable && hidden.includes(f.key)),
  );
}

/** Whether there is anything for a user to choose. */
export const choosable = (columns: Field[], options: Options) =>
  !!options.reorderable_columns || columns.some((f) => f.toggleable);

/** The state a change starts from: what was chosen, else what the app set. */
const current = (columns: Field[], chosen: Chosen | undefined, options: Options): Chosen => ({
  hidden: chosen ? chosen.hidden : hiddenAtFirst(columns),
  order: arranged(columns, chosen, { reorderable: !!options.reorderable_columns }).map((f) => f.key),
});

/** The choice with column `column` turned on if it was off, and off if it was on. */
export function toggledColumn(columns: Field[], chosen: Chosen | undefined, options: Options, column: string): Chosen {
  const now = current(columns, chosen, options);
  const hidden = now.hidden.includes(column) ? now.hidden.filter((k) => k !== column) : [...now.hidden, column];
  return { ...now, hidden };
}

/** The choice with `column` put at place `to` among the columns. */
export function movedColumn(columns: Field[], chosen: Chosen | undefined, options: Options, column: string, to: number): Chosen {
  const now = current(columns, chosen, options);
  const without = now.order.filter((k) => k !== column);
  without.splice(Math.max(0, Math.min(to, without.length)), 0, column);
  return { ...now, order: without };
}
