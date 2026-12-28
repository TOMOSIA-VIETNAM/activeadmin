import { MAX_SORT, type Order } from './sort.ts';

/** What a row shows for a column, to tell which group it belongs in. */
type Shown = {
  _labels?: Record<string, string | string[]>;
  _formatted?: Record<string, string>;
} & Record<string, unknown>;

/**
 * The order a grouped list asks for: by the group's column first, so a group's
 * rows are together, then by what the user sorted by.
 */
export function groupedOrder(group: string, order: Order[]): Order[] {
  return [{ key: group, descending: false }, ...order.filter((o) => o.key !== group)].slice(0, MAX_SORT);
}

/** The words for a row's group: a record's name, the app's wording, or the value. */
export function groupLabel(key: string, row: Shown, options: readonly { value: string; label: string }[] = []): string {
  const label = row._labels?.[key];
  if (typeof label === 'string' && label) return label;
  const formatted = row._formatted?.[key];
  if (formatted) return formatted;
  const raw = row[key];
  if (raw === null || raw === undefined || raw === '') return '';
  const text = String(raw);
  return options.find((option) => option.value === text)?.label ?? text;
}

export type Run<T> = { key: string; label: string; rows: T[] };

/** The rows cut where the group changes, in order. */
export function groupRuns<T extends Shown>(key: string, rows: T[], options?: readonly { value: string; label: string }[]): Run<T>[] {
  const runs: Run<T>[] = [];
  for (const row of rows) {
    const value = JSON.stringify(row[key] ?? null);
    const last = runs[runs.length - 1];
    if (last && last.key === value) last.rows.push(row);
    else runs.push({ key: value, label: groupLabel(key, row, options), rows: [row] });
  }
  return runs;
}
