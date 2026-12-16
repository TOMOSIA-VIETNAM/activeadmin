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

/** What a filter waits on, by the filter's key. */
export type Waits = Record<string, { key: string; values: string[] } | null | undefined>;

/** The filters that wait, by key, of a resource's columns and filters of its own. */
export function waitsOf(fields: { key: string; filter_when?: Waits[string] }[], custom: { key: string; when: Waits[string] }[]): Waits {
  return Object.fromEntries([
    ...fields.map((f) => [f.key, f.filter_when] as const),
    ...custom.map((f) => [f.key, f.when] as const),
  ].filter(([, when]) => when));
}

/** Whether the filter `key` is shown, given what the filters are set to. */
export function isShown(waits: Waits, key: string, values: Values): boolean {
  const when = waits[key];
  if (!when) return true;
  // One that takes several counts if any of them is wanted.
  return (values[when.key] ?? '').split(',').some((one) => one !== '' && when.values.includes(one));
}

/**
 * What the filters are set to, less the filters not shown. One that waits on
 * another that is itself waiting counts as not set, so it goes too.
 */
export function shownOnly(waits: Waits, values: Values): Values {
  const kept = { ...values };
  const base = (key: string) => key.split('.')[0];
  for (let again = true; again; ) {
    again = false;
    for (const key of Object.keys(kept)) {
      if (kept[key] && !isShown(waits, base(key), kept)) {
        delete kept[key];
        again = true;
      }
    }
  }
  return kept;
}
