// What every file input does before and after sending.

import type { Field } from '../../api/api';
import { t } from '../../lib/i18n';

/** What a `file` field takes when it doesn't say. */
const MAX_BYTES = 10 * 1024 * 1024;

/** Why a file isn't worth sending, if it isn't: the server would refuse it. */
export function tooBig(field: Field, file: File): string | undefined {
  const limit = field.max_size ?? MAX_BYTES;
  if (file.size <= limit) return undefined;
  const size = `${Math.round((limit / 1024 / 1024) * 10) / 10} MB`;
  return t('form.too_big', { field: field.label, size });
}
