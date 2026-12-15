// A key-value field as rows. The server side is `resource/field/key_value.rs`.

export type Pair = { id: number; key: string; value: string };

let counter = 0;
const pair = (key: string, value: string): Pair => ({ id: counter++, key, value });

/** A row with nothing in it, to type into. */
export const blankPair = () => pair('', '');

/** The rows for `value`: those it has, or with `fixed` keys all of those, in that order. */
export function toPairs(value: unknown, fixed: string[] = []): Pair[] {
  const held = value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
  const text = (key: string) => (typeof held[key] === 'string' ? (held[key] as string) : '');
  if (fixed.length) return fixed.map((key) => pair(key, text(key)));
  return Object.keys(held).map((key) => pair(key, text(key)));
}

/**
 * What the form sends for `rows`: the object they make. If two rows share a
 * key, or a row has a value but no key, the rows as they are instead, which
 * the server refuses, naming the field, rather than quietly dropping one.
 */
export function fromPairs(rows: Pair[], fixed: string[] = []): Record<string, string> | string[][] {
  if (fixed.length) return Object.fromEntries(rows.map((r) => [r.key, r.value]));
  // A row not yet filled in is nothing.
  const filled = rows.filter((r) => r.key.trim() !== '' || r.value !== '');
  const keys = filled.map((r) => r.key);
  const fine = keys.every((k) => k.trim() !== '') && new Set(keys).size === keys.length;
  return fine ? Object.fromEntries(filled.map((r) => [r.key, r.value])) : filled.map((r) => [r.key, r.value]);
}

/** `key: value; key: value`, as a line reads. */
export function pairsText(value: unknown): string {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return '';
  return Object.entries(value as Record<string, unknown>)
    .map(([key, v]) => `${key}: ${String(v ?? '')}`)
    .join('; ');
}
