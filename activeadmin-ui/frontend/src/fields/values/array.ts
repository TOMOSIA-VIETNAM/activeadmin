import type { Field } from '../../api/api.ts';

type ArrayRow = Record<string, unknown>;

const object = (value: unknown): value is ArrayRow =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

export function arrayRows(value: unknown): ArrayRow[] {
  let rows = value;
  if (typeof value === 'string') {
    try {
      rows = JSON.parse(value);
    } catch {
      return [];
    }
  }
  return Array.isArray(rows) && rows.every(object) ? rows : [];
}

export function arrayColumns(field: Field, rows: ArrayRow[]) {
  return field.array?.columns.length
    ? field.array.columns
    : [...new Set(rows.flatMap((row) => Object.keys(row)))].sort().map((key) => ({ key, label: key }));
}

export function cellWords(value: unknown): string {
  if (value == null) return '—';
  return typeof value === 'string' ? value : JSON.stringify(value);
}

export function arrayWords(field: Field, value: unknown): string {
  const rows = arrayRows(value);
  const columns = arrayColumns(field, rows);
  return rows.map((row) =>
    columns.filter(({ key }) => Object.hasOwn(row, key)).map(({ key, label }) => `${label}=${cellWords(row[key])}`).join(', '),
  ).join('; ');
}
