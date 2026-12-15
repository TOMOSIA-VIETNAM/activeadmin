import type { ReactNode } from 'react';
import type { Field, Row } from '../api';

/** What a kind is given to show a stored value that isn't blank. */
export type Shown = {
  field: Field;
  row: Row;
  /** The stored value; never blank. */
  value: unknown;
  recordUrl: string;
  /** Room to show more, as on the detail page. */
  large?: boolean;
};

/** Draws a value, or `undefined` to leave it to the plain text. */
export type Show = (shown: Shown) => ReactNode | undefined;
