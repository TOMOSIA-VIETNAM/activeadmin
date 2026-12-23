// A `repeater` or `blocks` field as items. The server side is
// `resource/field/repeater.rs` and `blocks.rs`.

import type { Field } from '../../api/api';

type Data = Record<string, unknown>;

export type Item = {
  id: number;
  data: Data;
  /** The type of a block. */
  type?: string;
  /** A block of a type that is gone, as it came: it can only be sent back. */
  stored?: Data;
};

let counter = 0;
const item = (data: Data, rest?: Pick<Item, 'type' | 'stored'>): Item => ({ id: counter++, data, ...rest });

const isObject = (v: unknown): v is Data => !!v && typeof v === 'object' && !Array.isArray(v);

/** The items for `value`, that of `field`: the objects it holds, in order. */
export function toItems(field: Field, value: unknown): Item[] {
  if (!Array.isArray(value)) return [];
  return value.filter(isObject).map((v) => {
    if (field.kind !== 'blocks') return item({ ...v });
    return item(isObject(v.data) ? { ...v.data } : {}, { type: String(v.type ?? ''), ...(v.unavailable ? { stored: v } : {}) });
  });
}

/** What the form sends for `items`. */
export const fromItems = (items: Item[]): Data[] => items.map((i) => i.stored ?? (i.type === undefined ? i.data : { type: i.type, data: i.data }));

/** What says which fields an item of `field` has: the list itself, or the type of the block, if it is still there. */
export const schemaOf = (field: Field, type: string | undefined): Field | undefined =>
  field.kind === 'blocks' ? field.items?.find((block) => block.key === type) : field;

/** What a field of `kind` holds while it is empty. */
const blankOf = (kind: Field['kind']) => (kind === 'boolean' ? false : ['tags', 'multi_select', 'files', 'repeater', 'blocks'].includes(kind) ? [] : '');

/** What heads an item: the value of its title field if it has one, else its number. */
export const titleOf = (data: Data, key: string | undefined, at: number) => {
  const text = key ? String(data[key] ?? '').trim() : '';
  return text || `#${at + 1}`;
};

/** An item with nothing in it yet: each field's default, and "no" for a checkbox. A block is of `type`. */
export function blankItem(fields: Field[], type?: string): Item {
  const data = Object.fromEntries(fields.map((f) => [f.key, f.default ?? blankOf(f.kind)]));
  return item(data, type === undefined ? undefined : { type });
}

/** Another item holding what `source`, one of `field`, holds. Direct uploads stay with the one they were made for. */
export function copyItem(field: Field, source: Item): Item {
  const parts = schemaOf(field, source.type)?.items ?? [];
  return item(structuredClone(copyData(parts, source.data)), source.type === undefined ? undefined : { type: source.type });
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

/** What `value`, that of the list `field`, holds at `path` of keys, through the items of each list on the way. A block's type is one of the keys. */
export function valuesUnder(field: Field, value: unknown, path: string[]): unknown[] {
  const [key, ...rest] = path;
  const items = Array.isArray(value) ? value.filter(isObject) : [];
  const part = field.items?.find((p) => p.key === key);
  if (field.kind === 'blocks') {
    const data = items.filter((i) => i.type === key).map((i) => i.data);
    return part ? valuesUnder(part, data, rest) : [];
  }
  const held = items.flatMap((i) => (key in i ? [i[key]] : []));
  if (!rest.length) return held;
  return part ? held.flatMap((v) => valuesUnder(part, v, rest)) : [];
}

function copyData(parts: Field[], data: Data): Data {
  const copy = { ...data };
  for (const part of parts) {
    if (part.direct_upload) copy[part.key] = part.kind === 'files' ? [] : '';
    else if (part.items) copy[part.key] = withoutDirectUploads(part, copy[part.key]);
  }
  return copy;
}

/**
 * The value of the list `field` for a copy of the record: files uploaded
 * straight to storage stay with the one they were uploaded for, and so do
 * blocks of a type that is gone.
 */
export function withoutDirectUploads(field: Field, value: unknown): unknown {
  if (!Array.isArray(value)) return value;
  if (field.kind !== 'blocks') return value.map((data: Data) => copyData(field.items ?? [], data));
  return value.flatMap((block: Data) => {
    const schema = schemaOf(field, String(block.type));
    return schema && isObject(block.data) ? [{ type: schema.key, data: copyData(schema.items ?? [], block.data) }] : [];
  });
}

/**
 * Where an item dragged from `from` goes when let go at height `y`, among items
 * spanning `boxes`: after every other item whose middle is above it.
 */
export const dropIndex = (y: number, boxes: { top: number; bottom: number }[], from: number) =>
  boxes.filter((box, at) => at !== from && (box.top + box.bottom) / 2 < y).length;

/**
 * Items on one line, such as in the history: `label: Docs, url: /docs; label: Blog`,
 * a list inside in brackets. A block is headed by its type, `Heading (text: Hi)`,
 * and one whose type is gone reads as `gone` says.
 */
export function itemsText(
  field: Field,
  value: unknown,
  show: (part: Field, value: unknown, item: Data, type: string | undefined) => string,
  gone: (type: string) => string = String,
): string {
  if (!Array.isArray(value)) return '';
  const fields = (parts: Field[], data: Data, type?: string) =>
    parts
      .filter(({ key }) => data[key] !== null && data[key] !== undefined && data[key] !== '' && !(Array.isArray(data[key]) && (data[key] as unknown[]).length === 0))
      .map((part) => {
        const text = show(part, data[part.key], data, type);
        return `${part.key}: ${part.items && (part.kind === 'repeater' || part.kind === 'blocks') ? `[${text}]` : text}`;
      })
      .join(', ');
  return value
    .filter(isObject)
    .map((v) => {
      if (field.kind !== 'blocks') return fields(field.items ?? [], v);
      const schema = schemaOf(field, String(v.type));
      if (!schema) return gone(String(v.type ?? ''));
      const text = fields(schema.items ?? [], isObject(v.data) ? v.data : {}, schema.key);
      return text ? `${schema.label} (${text})` : schema.label;
    })
    .join('; ');
}
