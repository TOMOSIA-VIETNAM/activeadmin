import { ApiError } from '../../api/api';
import { recordMessage } from '../../lib/i18n';

/** Keep the server's explanation and leave session expiry to the app. */
export function recordFailure(
  resource: string,
  key: 'create_failed' | 'update_failed' | 'delete_failed',
  error: unknown,
) {
  if (!(error instanceof Error) || (error instanceof ApiError && error.status === 401)) return error;
  return new Error(`${recordMessage(resource, key)} ${error.message}`, { cause: error });
}
