// A repeater field as items. The server side is `resource/field/repeater.rs`.

import type { Field } from '../../api/api';

export type Item = { id: number; data: Record<string, unknown> };

let counter = 0;
const item = (data: Record<string, unknown>): Item => ({ id: counter++, data });

/** The items for `value`: the objects it holds, in order. */
export function toItems(value: unknown): Item[] {
  if (!Array.isArray(value)) return [];
  return value.filter((v) => v && typeof v === 'object' && !Array.isArray(v)).map((v) => item({ ...(v as Record<string, unknown>) }));
}

/** What the form sends for `items`. */
export const fromItems = (items: Item[]): Record<string, unknown>[] => items.map((i) => i.data);

/** What a field of `kind` holds while it is empty. */
const blankOf = (kind: Field['kind']) => (kind === 'boolean' ? false : ['tags', 'multi_select', 'files', 'repeater'].includes(kind) ? [] : '');

/** What heads an item: the value of its title field if it has one, else its number. */
export const titleOf = (data: Record<string, unknown>, key: string | undefined, at: number) => {
  const text = key ? String(data[key] ?? '').trim() : '';
  return text || `#${at + 1}`;
};

/** An item with nothing in it yet: each field's default, and "no" for a checkbox. */
export function blankItem(fields: Field[]): Item {
  return item(Object.fromEntries(fields.map((f) => [f.key, f.default ?? blankOf(f.kind)])));
}

/** `items` with the one at `from` moved to where `to` is; out of range changes nothing. */
export function move<T>(items: T[], from: number, to: number): T[] {
  if (from === to || from < 0 || to < 0 || from >= items.length || to >= items.length) return items;
  const next = items.slice();
  next.splice(to, 0, next.splice(from, 1)[0]);
  return next;
}

/** Where a message for part of an item is kept in the form's errors; `list` is where the list's own is. */
export const errorKey = (list: string, at: number, part: string) => `${list}.${at}.${part}`;

/** Whether any message in `errors` is for an item of `list`, however deep. */
export const hasItemErrors = (list: string, errors: Record<string, string>) => Object.keys(errors).some((k) => k.startsWith(`${list}.`));

/** `errors` without the messages for parts of the items of `list`. */
export const withoutItemErrors = (list: string, errors: Record<string, string>) =>
  Object.fromEntries(Object.entries(errors).filter(([k]) => !k.startsWith(`${list}.`)));

/** The address of `key`, a field of the items behind `url`, which may have a query. */
export function partUrl(url: string, key: string): string {
  const [path, ...query] = url.split('?');
  return [`${path}.${encodeURIComponent(key)}`, ...query].join('?');
}

/** What `value` holds at `path` of keys, through the items of each list on the way. */
export function valuesUnder(value: unknown, path: string[]): unknown[] {
  return path.reduce<unknown[]>(
    (found, key) =>
      found.flatMap((list) =>
        Array.isArray(list) ? list.flatMap((item) => (item && typeof item === 'object' && key in item ? [(item as Record<string, unknown>)[key]] : [])) : [],
      ),
    [value],
  );
}

/** `items` for a copy of the record: files uploaded straight to storage stay with the one they were uploaded for. */
export function withoutDirectUploads(fields: Field[], items: unknown): unknown {
  if (!Array.isArray(items)) return items;
  return items.map((item: Record<string, unknown>) => {
    const copy = { ...item };
    for (const field of fields) {
      if (field.direct_upload) copy[field.key] = field.kind === 'files' ? [] : '';
      else if (field.items) copy[field.key] = withoutDirectUploads(field.items, copy[field.key]);
    }
    return copy;
  });
}

/**
 * Where an item dragged from `from` goes when let go at height `y`, among items
 * spanning `boxes`: after every other item whose middle is above it.
 */
export const dropIndex = (y: number, boxes: { top: number; bottom: number }[], from: number) =>
  boxes.filter((box, at) => at !== from && (box.top + box.bottom) / 2 < y).length;

/** Items on one line, such as in the history: `label: Docs, url: /docs; label: Blog`, a list inside in brackets. */
export function itemsText(value: unknown, parts: Field[], show: (part: Field, value: unknown, item: Record<string, unknown>) => string): string {
  if (!Array.isArray(value)) return '';
  return value
    .filter((v) => v && typeof v === 'object')
    .map((item: Record<string, unknown>) =>
      parts
        .filter(({ key }) => item[key] !== null && item[key] !== undefined && item[key] !== '' && !(Array.isArray(item[key]) && (item[key] as unknown[]).length === 0))
        .map((part) => {
          const text = show(part, item[part.key], item);
          return `${part.key}: ${part.kind === 'repeater' ? `[${text}]` : text}`;
        })
        .join(', '),
    )
    .join('; ');
}
