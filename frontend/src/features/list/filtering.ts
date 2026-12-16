// What a list's filters are set to before anyone touches them, and how the
// address notes what has been changed since.

/** A filter's value by key; one that's missing or empty lets everything through. */
export type Values = Record<string, string>;

/** Count active filters, including a range with one or both ends set. */
export function appliedCount(values: Values): number {
  return new Set(Object.keys(values).filter((key) => values[key]).map((key) => key.split('.')[0])).size;
}

/** Add or take away `value` from a comma-separated pick, keeping the options' order. */
export function toggled(picked: string, value: string, options: string[]): string {
  const now = new Set(picked ? picked.split(',') : []);
  if (!now.delete(value)) now.add(value);
  return options.filter((o) => now.has(o)).join(',');
}

/** The filters that differ from `usual`, including usual ones now emptied. */
export function changed(values: Values, usual: Values): [string, string][] {
  const keys = new Set([...Object.keys(values), ...Object.keys(usual)]);
  return [...keys]
    .map((key): [string, string] => [key, values[key] ?? ''])
    .filter(([key, value]) => value !== (usual[key] ?? ''));
}
