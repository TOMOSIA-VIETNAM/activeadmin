// What each applied filter is called on its chip: "Status: Draft", "Price: 10 – 50".
import type { CustomFilter, Field } from '../../api/api';
import { placesOf, showMoney } from '../../fields/values/money.ts';
import type { Values } from './filtering';
import { splitIds } from '../../lib/ids.ts';

export type Chip = {
  /** What tells it from the others. */
  id: string;
  label: string;
  /** The values that make it up; taking it away empties them all. */
  keys: string[];
  /** What it is set to, if known without asking the server. */
  text?: string;
  /** A record the filter names, which only the server can word. */
  relation?: { field: string; ids: string[] };
};

export type Words = { yes: string; no: string; from: string; to: string; locale: string };

/** Kinds narrowed by two ends, as the filters draw them. */
const RANGES = ['number', 'money', 'date', 'time', 'datetime'];

const named = (options: { value: string; label: string }[], value: string) =>
  options.find((o) => o.value === value)?.label ?? value;

function rangeText(field: Field, from: string, to: string, words: Words): string {
  const one = (end: string) => {
    if (!end) return '';
    const units = Number(end);
    if (field.kind === 'money' && field.currency && Number.isFinite(units)) {
      return showMoney(units, field.currency, placesOf(field, field.currency), words.locale);
    }
    return end;
  };
  if (from && to) return `${one(from)} – ${one(to)}`;
  return from ? `${words.from} ${one(from)}` : `${words.to} ${one(to)}`;
}

function textOf(field: Field, value: string, words: Words): string {
  if (field.kind === 'boolean' || field.kind === 'stamp') return value === 'true' ? words.yes : words.no;
  const options = field.kind === 'tags' ? (field.suggestions ?? []).map((v) => ({ value: v, label: v })) : field.options;
  if (field.filter_many) return value.split(',').map((v) => named(options, v)).join(', ');
  return options.length ? named(options, value) : value;
}

/** One chip for each filter that is set, in the order the filters are drawn. */
export function chipsOf(fields: Field[], custom: CustomFilter[], values: Values, words: Words): Chip[] {
  const chips: Chip[] = [];
  for (const field of fields) {
    if (RANGES.includes(field.kind)) {
      const keys = [`${field.key}.from`, `${field.key}.to`];
      const [from, to] = keys.map((k) => values[k] ?? '');
      if (from || to) chips.push({ id: field.key, label: field.label, keys, text: rangeText(field, from, to, words) });
      continue;
    }
    const value = values[field.key];
    if (!value) continue;
    const chip = { id: field.key, label: field.label, keys: [field.key] };
    chips.push(field.kind === 'belongs_to' ? { ...chip, relation: { field: field.key, ids: field.filter_many ? splitIds(value) : [value] } } : { ...chip, text: textOf(field, value, words) });
  }
  for (const filter of custom) {
    const value = values[filter.key];
    if (!value) continue;
    const choices = filter.choices;
    const text = !choices ? value : filter.many ? value.split(',').map((v) => named(choices, v)).join(', ') : named(choices, value);
    chips.push({ id: filter.key, label: filter.label, keys: [filter.key], text });
  }
  return chips;
}
