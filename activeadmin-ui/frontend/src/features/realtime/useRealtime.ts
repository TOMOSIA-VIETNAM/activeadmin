import { useEffect, useRef } from 'react';
import type { Id } from '../../api/api';
import { joinIds, splitIds } from '../../lib/ids.ts';
import { realtimeOffered } from '../../lib/realtime';
import type { Heard } from './connection';

/**
 * While `ids` of `resource` are on screen, call `heard` with those that someone
 * else changed, or records that are new. Nothing happens without `ids`, or in
 * a panel without `realtime`, whose pages don't load the connection either.
 * `asOf` holds when they were asked for, by `performance.now()`.
 */
export function useRealtime(
  resource: string,
  ids: Id[] | undefined,
  heard: (heard: Heard) => void,
  asOf: { readonly current: number },
) {
  const latest = useRef(heard);
  latest.current = heard;
  const key = ids && joinIds(ids);
  useEffect(() => {
    if (!realtimeOffered() || key === undefined) return;
    let gone = false;
    let stop: (() => void) | undefined;
    void import('./connection').then(({ watch }) => {
      if (gone) return;
      const watched = { resource, ids: splitIds(key), asOf: asOf.current };
      stop = watch({ ...watched, heard: (told) => latest.current(told) });
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [resource, key]);
}
