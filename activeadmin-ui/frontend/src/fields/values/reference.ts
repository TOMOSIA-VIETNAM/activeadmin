import type { Id } from '../../api/api';

export function selectedReference(value: unknown): { type: string; id: Id } | undefined {
  if (!value || typeof value !== 'object' || !('type' in value) || !('id' in value)) return undefined;
  if (typeof value.type !== 'string' || (typeof value.id !== 'string' && typeof value.id !== 'number')) return undefined;
  return { type: value.type, id: value.id };
}
