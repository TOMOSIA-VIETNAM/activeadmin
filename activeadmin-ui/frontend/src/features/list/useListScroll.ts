import { useLayoutEffect, useRef } from 'react';
import { LEAVING } from '../../app/route';

// Each history entry can have a different scroll position for the same URL.
const positions = new Map<string, number>();
const openedAt = Date.now();
let entries = 0;

export function useListScroll(enabled: boolean, ready: boolean) {
  const pending = useRef<number | undefined>(undefined);

  useLayoutEffect(() => {
    if (!enabled) return;
    const key = (history.state?.infiniteList as string | undefined) ?? `${openedAt}-${++entries}`;
    history.replaceState({ ...history.state, infiniteList: key }, '');
    pending.current = positions.get(key);
    positions.delete(key);

    const save = () => {
      // If the list is left before it loads, keep its pending position.
      positions.set(key, pending.current ?? window.scrollY);
    };
    window.addEventListener(LEAVING, save);
    return () => {
      window.removeEventListener(LEAVING, save);
      pending.current = undefined;
    };
  }, [enabled]);

  useLayoutEffect(() => {
    if (!ready || pending.current === undefined) return;
    window.scrollTo({ top: pending.current, behavior: 'instant' });
    pending.current = undefined;
  }, [enabled, ready]);
}
