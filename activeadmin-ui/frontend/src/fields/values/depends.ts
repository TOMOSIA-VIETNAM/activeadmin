// Choices that follow other fields. The server side is `resource/depends.rs`.

import type { Field } from '../../api/api';

/** `values` after `changed`, without the choices and the focal point that depended on it. */
export function clearDependents(fields: Field[], values: Record<string, unknown>, changed: string): Record<string, unknown> {
  return fields
    .filter((f) => f.depends_on?.includes(changed) || f.focal_of === changed)
    .reduce((left, f) => {
      const blank = f.kind === 'multi_select' || f.kind === 'many_to_many' ? [] : null;
      return clearDependents(fields, { ...left, [f.key]: blank }, f.key);
    }, values);
}

/** Where to ask for `field`'s choices, saying what it depends on. */
export function withParents(url: string, field: Field, record: Record<string, unknown> = {}): string {
  if (!url || !field.depends_on?.length) return url;
  const said = new URLSearchParams(field.depends_on.map((key) => [`with.${key}`, String(record[key] ?? '')]));
  return `${url}${url.includes('?') ? '&' : '?'}${said}`;
}
