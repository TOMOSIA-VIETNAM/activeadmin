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

/** What a filter waits on, by the filter's key; `many` when the other takes several. */
export type Waits = Record<string, { key: string; values: string[]; many?: boolean }>;

type When = { key: string; values: string[] } | null | undefined;

/** The filters that wait, by key, of a resource's columns and filters of its own. */
export function waitsOf(
  fields: { key: string; filter_when?: When; filter_many?: boolean }[],
  custom: { key: string; when?: When; many?: boolean }[],
): Waits {
  const many = new Set([...fields.filter((f) => f.filter_many), ...custom.filter((f) => f.many)].map((f) => f.key));
  const all = [
    ...fields.map((f) => [f.key, f.filter_when] as const),
    ...custom.map((f) => [f.key, f.when] as const),
  ];
  return Object.fromEntries(
    all.flatMap(([key, when]) => (when ? [[key, { ...when, many: many.has(when.key) }]] : [])),
  );
}

/** Whether the filter `key`, or a range's end of it, is shown, given what the filters are set to. */
export function isShown(waits: Waits, key: string, values: Values): boolean {
  const when = waits[key.split('.')[0]];
  if (!when) return true;
  const set = values[when.key] ?? '';
  // One that takes several counts if any of them is wanted.
  return (when.many ? set.split(',') : [set]).some((one) => one !== '' && when.values.includes(one));
}

/**
 * What the filters are set to, less the filters not shown. One that waits on
 * another that is itself waiting counts as not set, so it goes too.
 */
export function shownOnly(waits: Waits, values: Values): Values {
  const kept = { ...values };
  for (let again = true; again; ) {
    again = false;
    for (const key of Object.keys(kept)) {
      if (kept[key] && !isShown(waits, key, kept)) {
        delete kept[key];
        again = true;
      }
    }
  }
  return kept;
}

/**
 * What the address has to say: what differs from `usual`, but nothing of a
 * filter that isn't shown, which has no value to keep.
 */
export function noted(waits: Waits, values: Values, usual: Values): [string, string][] {
  return changed(values, usual).filter(([key, value]) => value !== '' || isShown(waits, key, values));
}
