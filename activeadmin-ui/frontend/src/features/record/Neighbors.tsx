import { useState } from 'react';
import { segment } from '../../lib/ids.ts';
import KeyHint from '../../components/KeyHint';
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

  /** Open the nearest record of the page a cursor points at. */
  const follow = async (cursor: string, forward: boolean) => {
    const query = new URLSearchParams(trail.query);
    query.set('cursor', cursor);
    const list = await request<List>(`${endpoint(resource)}?${query}`);
    const ids = list.rows.map((r) => r.id);
    const unseen = ids.filter((other) => !trail.ids.includes(other));
    const target = forward ? unseen[0] : unseen.at(-1);
    if (target === undefined) return;
    const address = new URLSearchParams(trail.address);
    address.set('cursor', cursor);
    remember(resource.name, {
      ...trail,
      query: query.toString(),
      address: address.toString(),
      more: list.more,
      cursors: list.cursors,
      ids,
    });
    go(`${href(resource.name)}/${segment(target)}`);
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
    go(`${href(resource.name)}/${segment(target)}`);
  };

  const move = async (step: Step, forward: boolean) => {
    if (!step || busy) return;
    if ('id' in step) return open(step.id);
    setBusy(true);
    try {
      if ('cursor' in step) return await follow(step.cursor, forward);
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

  if (!here) return null;
  const button = (step: Step, forward: boolean, label: string, mark: string) => (
    <button
      type="button"
      data-hotkey={forward ? 'next_record' : 'previous_record'}
      className="btn px-3"
      title={label}
      aria-label={label}
      disabled={!step || busy}
      onClick={() => move(step, forward)}
    >
      {mark} <KeyHint action={forward ? 'next_record' : 'previous_record'} />
    </button>
  );
  return (
    <div className="flex items-center gap-2 text-sm text-slate-500">
      {button(here.before, false, t('actions.previous_record'), '‹')}
      {here.position !== undefined && (
        <span className="tabular-nums">
          {here.position}
          {trail.total !== null && ` / ${trail.total}`}
        </span>
      )}
      {button(here.after, true, t('actions.next_record'), '›')}
    </div>
  );
}
