import type { Field } from '../../api/api';

export function enabledKeys(field: Field, value: unknown): string[] {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return [];
  const flags = value as Record<string, unknown>;
  return field.options.filter((choice) => flags[choice.value] === true).map((choice) => choice.value);
}
