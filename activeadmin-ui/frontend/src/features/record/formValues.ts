import type { Field, Row } from '../../api/api';
import { addTags } from '../../fields/values/tags';
import { splitIds } from '../../lib/ids.ts';

const jsonText = (value: unknown) => (value === null ? '' : JSON.stringify(value, null, 2));

/** A loaded record as the form edits it: JSON as text. */
export const editable = (fields: Field[], row: Row): Record<string, unknown> => ({
  ...row,
  ...Object.fromEntries(fields.filter((f) => f.kind === 'json').map((f) => [f.key, jsonText(row[f.key])])),
});

/** What a new record's form starts with. */
export const defaults = (fields: Field[]) =>
  Object.fromEntries(
    fields
      .filter((f) => f.default !== null)
      .map((f) => [f.key, f.kind === 'json' ? jsonText(f.default) : f.default]),
  );

/** `text` from the address as the form holds it, or nothing if it can't be. */
function fromAddress(field: Field, text: string): unknown {
  switch (field.kind) {
    case 'boolean':
    case 'stamp':
      return text === 'true' ? true : text === 'false' ? false : undefined;
    case 'money':
      return /^-?\d+$/.test(text) ? text : undefined;
    case 'number':
      return text.trim() && Number.isFinite(Number(text)) ? text : undefined;
    case 'select':
    case 'status':
      return field.options.some((o) => o.value === text) ? text : undefined;
    case 'multi_select': {
      const chosen = text.split(',');
      const known = field.options.map((o) => o.value);
      return chosen.every((value) => known.includes(value)) ? chosen : undefined;
    }
    case 'tags':
      return addTags([], text, field.only_suggestions ? field.suggestions : undefined);
    case 'many_to_many':
      // Ids as the server sends them, so the boxes tick.
      return splitIds(text);
    default:
      return text;
  }
}

/** What a link asks a new record to start with, as far as it's allowed to. */
export const prefilled = (fields: Field[], allowed: string[], start?: URLSearchParams) =>
  Object.fromEntries(
    fields
      .filter((f) => allowed.includes(f.key))
      .flatMap((f) => {
        const text = start?.get(`v.${f.key}`);
        const value = text == null ? undefined : fromAddress(f, text);
        return value === undefined ? [] : [[f.key, value]];
      }),
  );

export const readOnlyPreview = (field: Field) => field.kind === 'record_link' || (field.kind === 'array' && field.readonly);
