import { apiPath } from '../../lib/panelPath.ts';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { ApiError, type Card, request } from '../../api/api';
import { t } from '../../lib/i18n';

/**
 * `pageRange` is the range picked for the whole dashboard, given to the cards that follow it.
 * A new `reloads` loads the card again, past its cache.
 */
export function useDashboardCard(card: Card, onError?: (error: unknown) => void, cardBase = apiPath('dashboard'), pageRange?: string, reloads = 0) {
  const tile = useRef<HTMLElement>(null);
  const [visible, setVisible] = useState(!card.pending);
  const [result, setResult] = useState<Partial<Card>>();
  const [run, setRun] = useState({ range: card.range, force: false, revision: 0 });
  const [busy, setBusy] = useState(false);
  const [reloaded, setReloaded] = useState(reloads);
  const dashboard = onError !== undefined;
  const report = useEffectEvent((error: unknown) => onError?.(error));

  // A lazy card that hasn't been seen yet only takes note: it still waits to be seen.
  if (pageRange !== undefined && pageRange !== run.range) {
    setResult({ data: undefined, error: undefined, pending: true });
    setRun((previous) => ({ range: pageRange, force: false, revision: previous.revision + 1 }));
  }

  if (reloads !== reloaded) {
    setReloaded(reloads);
    setRun((previous) => ({ ...previous, force: true, revision: previous.revision + 1 }));
  }

  useEffect(() => {
    if (visible || !tile.current) return;
    if (typeof IntersectionObserver !== 'function') {
      setVisible(true);
      return;
    }
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) setVisible(true);
    });
    observer.observe(tile.current);
    return () => observer.disconnect();
  }, [visible]);

  useEffect(() => {
    if (!dashboard || !visible) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;

    function schedule() {
      if (active && card.refresh_ms) timer = setTimeout(() => void load(false), card.refresh_ms);
    }

    async function load(force: boolean) {
      setBusy(true);
      const range = run.range ? `?${new URLSearchParams({ range: run.range })}` : '';
      try {
        const next = await request<Card>(`${cardBase}/${encodeURIComponent(card.key)}${range}`, force ? 'POST' : 'GET');
        if (active) setResult({ data: next.data, error: next.error, pending: false });
      } catch (error) {
        if (!active) return;
        if (error instanceof ApiError && error.status === 401) report(error);
        setResult({ data: undefined, error: t('errors.card_failed'), pending: false });
      } finally {
        if (active) {
          setBusy(false);
          schedule();
        }
      }
    }

    if (card.pending || run.revision) void load(run.force);
    else schedule();

    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [dashboard, visible, run, card.key, card.pending, card.refresh_ms, cardBase]);

  function reload(range: string | undefined, force: boolean) {
    setVisible(true);
    if (range !== run.range) setResult({ data: undefined, error: undefined, pending: true });
    setRun((previous) => ({ range, force, revision: previous.revision + 1 }));
  }

  return { tile, shown: { ...card, ...result }, range: run.range, busy, reload };
}
