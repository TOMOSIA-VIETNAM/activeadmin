import { useEffect, useState } from 'react';
import { ApiError, endpoint, request, type Resource } from '../../api/api';

export type Taken = { mine: boolean; expires_in?: number; by?: string };

/**
 * Hold the lock on record `id` while its form is open: take it, keep it with a
 * sign of life now and then, and let go of it on leaving. If someone else has
 * it, `heldBy` says who, and `takeOver` takes it from them. A resource without
 * locks (no `lock_seconds`) never holds one.
 */
export function useRecordLock(resource: Resource, id: string | undefined) {
  const seconds = resource.lock_seconds;
  const [heldBy, setHeldBy] = useState<string>();
  const url = id && seconds ? `${endpoint(resource, id)}/lock` : undefined;

  const ask = (take: boolean) =>
    request<Taken>(take ? `${url}?take=true` : url!, 'POST')
      .then(() => setHeldBy(undefined))
      .catch((error) => {
        // Someone has it: say who. A form that can't tell is left to save, and
        // be told by the server.
        if (error instanceof ApiError && error.status === 409) {
          setHeldBy(typeof error.body?.by === 'string' ? error.body.by : '');
        }
      });

  useEffect(() => {
    if (!url) return;
    ask(false);
    // Often enough that one missed beat doesn't lose the lock.
    const beat = setInterval(() => ask(false), Math.max(5, seconds! / 3) * 1000);
    const release = () => void request(url, 'DELETE', undefined, { keepalive: true }).catch(() => undefined);
    addEventListener('pagehide', release);
    return () => {
      clearInterval(beat);
      removeEventListener('pagehide', release);
      release();
    };
  }, [url]);

  return { heldBy, takeOver: () => ask(true) };
}
