import type { ReactNode } from 'react';
import type { Field, Row } from '../../api/api';

/** What a kind is given to show a stored value that isn't blank. */
export type Shown = {
  field: Field;
  row: Row;
  /** The stored value; never blank. */
  value: unknown;
  recordUrl: string;
  /** Room to show more, as on the detail page. */
  large?: boolean;
  interactive: boolean;
};

/**
 * Draws a value, or `undefined` to leave it to the plain text. A kind that
 * means something when blank says what in `blank`, in place of a dash.
 */
export type Show = ((shown: Shown) => ReactNode | undefined) & { blank?: (field: Field) => ReactNode };
