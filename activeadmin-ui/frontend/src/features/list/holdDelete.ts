import { endpoint, type Id, request, type Resource, shortId } from '../../api/api';
import { t } from '../../lib/i18n';
import { hold } from '../../lib/undo';
import { recordFailure } from '../record/recordFailure';

type Result = { deleted: number; failed: { id: Id; message: string }[] };

/**
 * Delete `ids` once the time to undo has passed (`Resource::undoable_delete`):
 * until then they are hidden, and the user is told what they did.
 */
export function holdDelete(resource: Resource, ids: Id[], message: string, onError: (e: unknown) => void) {
  const one = ids.length === 1;
  hold({
    resource: resource.name,
    ids: ids.map(String),
    message,
    seconds: resource.undo_seconds!,
    send: async (leaving) => {
      if (one) return void (await request(endpoint(resource, ids[0]), 'DELETE', undefined, { keepalive: leaving }));
      const { failed } = await request<Result>(`${endpoint(resource)}/bulk-delete`, 'POST', { ids }, { keepalive: leaving });
      if (failed.length) {
        const reasons = failed.map((f) => `#${shortId(f.id)}: ${f.message}`).join('; ');
        throw new Error(t('bulk.not_deleted', { count: failed.length, reasons }));
      }
    },
    failed: (error) => onError(one ? recordFailure(resource.name, 'delete_failed', error) : error),
  });
}
