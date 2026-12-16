import { useEffect, useRef, useState } from 'react';
import { endpoint, type Id, type List, request, type Resource } from '../../api/api';
import { around, movedUp, remember, type Step, type Trail } from '../list/browse';
import { t } from '../../lib/i18n';
import { go, href } from '../../app/route';

type Props = {
  resource: Resource;
  id: string;
  trail: Trail;
  onError: (e: unknown) => void;
};

/** To the record before and after this one in the list it was opened from. */
export default function Neighbors({ resource, id, trail, onError }: Props) {
  const [busy, setBusy] = useState(false);
  const here = around(trail, id);

  const fetchPage = async (page: number) => {
    const query = new URLSearchParams(trail.query);
    query.set('page', String(page));
    return request<List>(`${endpoint(resource)}?${query}`);
  };

  /** Open `id`, now that it's on `page`. */
  const open = (target: Id, page?: number, list?: List) => {
    if (page !== undefined && list) {
      const address = new URLSearchParams(trail.address);
      // The first page goes without saying, as the list writes it.
      if (page > 1) address.set('page', String(page));
      else address.delete('page');
      remember(resource.name, {
        ...trail,
        address: address.toString(),
        page,
        total: list.total,
        more: list.more,
        ids: list.rows.map((r) => r.id),
      });
    }
    go(`${href(resource.name)}/${target}`);
  };

  const move = async (step: Step, forward: boolean) => {
    if (!step || busy) return;
    if ('id' in step) return open(step.id);
    setBusy(true);
    try {
      let page = step.page;
      let list = await fetchPage(page);
      let ids = list.rows.map((r) => r.id);
      let target = forward ? movedUp(trail, id, ids) : ids.at(-1);
      // Nothing more on this page, so on to the next.
      if (target === undefined && forward && list.more) {
        list = await fetchPage(++page);
        ids = list.rows.map((r) => r.id);
        target = ids.find((other) => !trail.ids.includes(other));
      }
      if (target !== undefined) open(target, page, list);
    } catch (e) {
      onError(e);
    } finally {
      setBusy(false);
    }
  };

  const keys = useRef<(e: KeyboardEvent) => void>(() => {});
  keys.current = (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
    const typing = (e.target as HTMLElement).closest?.('input, textarea, select, [contenteditable]');
    if (typing || document.querySelector('dialog[open]')) return;
    const key = e.key.toLowerCase();
    if (key === 'j') move(here?.after, true);
    if (key === 'k') move(here?.before, false);
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => keys.current(e);
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, []);

  if (!here) return null;
  const button = (step: Step, forward: boolean, label: string, mark: string) => (
    <button
      type="button"
      className="btn px-3"
      title={label}
      aria-label={label}
      disabled={!step || busy}
      onClick={() => move(step, forward)}
    >
      {mark}
    </button>
  );
  return (
    <div className="flex items-center gap-2 text-sm text-slate-500">
      {button(here.before, false, t('actions.previous_record'), '‹')}
      <span className="tabular-nums">
        {here.position}
        {trail.total !== null && ` / ${trail.total}`}
      </span>
      {button(here.after, true, t('actions.next_record'), '›')}
    </div>
  );
}
