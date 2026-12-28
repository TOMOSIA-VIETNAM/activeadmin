import type { ReactNode } from 'react';
import type { Field, Id } from '../../api/api';

export type InputProps = {
  field: Field;
  /** The control's DOM id when the form shares a page with another form. */
  controlId?: string;
  value: unknown;
  onChange: (value: unknown) => void;
  onQuickCreate?: (resource: string, choicesUrl: string, select: (id: string) => void) => void;
  /** Where a `belongs_to` field loads its choices from. */
  choicesUrl: string;
  /** Where a `file` field sends its file. */
  uploadUrl: string;
  uploadRecord?: Id;
  /** The values around it, for a field another one says something about. */
  record?: Record<string, unknown>;
  /** Where the file already saved in a `file` field can be fetched. */
  savedUrl?: string;
  /** The form's messages, for a field that has parts of its own. */
  errors?: Record<string, string>;
  /** Where in `errors` the field's own message is, when that isn't under its key. */
  path?: string;
  /** Told when a field's parts are added, removed or moved, with the path of their list. */
  onReshape?: (path: string) => void;
  /** Told when an upload starts and ends, so the form can wait for it. */
  onBusy?: (busy: boolean) => void;
  onError: (e: unknown) => void;
};

/** Draws the input of a kind. */
export type Take = (props: InputProps) => ReactNode;

/** What a plain `<input>` of a field has. */
export const boxOf = (field: Field, id = field.key) => ({
  id,
  name: field.key,
  className: 'input',
  placeholder: field.placeholder ?? undefined,
  autoComplete: field.autocomplete,
});
