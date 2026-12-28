/** What of a form is saved by itself, apart from React. */

type Values = Record<string, unknown>;

/** A value as it'd be saved, so typing something and undoing it isn't a change. */
export const same = (value: unknown): string => {
  if (value === null || value === undefined || value === false || value === '') return '';
  if (Array.isArray(value)) {
    // Items of a list are compared whole, in their order. Elsewhere the order
    // things were ticked in doesn't matter.
    if (value.some((item) => item !== null && typeof item === 'object')) return JSON.stringify(value);
    return value.map(String).sort().join();
  }
  return typeof value === 'object' ? JSON.stringify(value) : String(value);
};

/** Of `body`, the `keys` that no longer hold what was last saved. */
export const pending = (body: Values, baseline: Values, keys: string[]): Values =>
  Object.fromEntries(
    keys.filter((key) => key in body && same(body[key]) !== same(baseline[key])).map((key) => [key, body[key]]),
  );

/**
 * `errors` without those of fields that were waiting to be saved and no longer
 * are: saved since, or put back as they were.
 */
export function outdated(errors: Record<string, string>, before: string[], now: string[]) {
  const gone = before.filter((key) => !now.includes(key));
  const kept = Object.entries(errors).filter(([key]) => !gone.includes(key.split('.')[0]));
  return kept.length === Object.keys(errors).length ? errors : Object.fromEntries(kept);
}

/**
 * The form once `sent` was saved and the record came back as `fresh`. What was
 * typed stays: only the `keys` left untouched since the last save, and those in
 * `locked`, take what the server says. The version always does.
 */
export function absorbed(
  values: Values,
  baseline: Values,
  sent: Values,
  fresh: Values,
  keys: string[],
  locked: string[] = [],
) {
  const next = { values: { ...values }, baseline: { ...baseline, ...sent } };
  for (const key of [...keys, '_version']) {
    if (!(key in fresh)) continue;
    const untouched = !(key in sent) && same(values[key]) === same(baseline[key]);
    if (untouched || locked.includes(key) || key === '_version') {
      next.values[key] = next.baseline[key] = fresh[key];
    }
  }
  return next;
}

/**
 * Whether the record, as `fresh`, is no longer what the form started from: by
 * its `_version`, or without one by what its `keys` hold.
 */
export function movedOn(fresh: Values, values: Values, baseline: Values, keys: string[]) {
  if (fresh._version !== undefined) return fresh._version !== values._version;
  return keys.some((key) => key in fresh && same(fresh[key]) !== same(baseline[key]));
}

/** Names one editing session, so the history can keep it as one entry. */
export const newSession = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, '0')).join('');

/** How long to wait before saving: longer each time it failed, up to a minute. */
export const retryAfter = (after: number, tries: number) =>
  tries === 0 ? after : Math.min(60_000, Math.max(after, 2_000) * 2 ** tries);
