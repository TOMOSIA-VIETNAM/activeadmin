import { isBig } from '../../lib/numbers';
import { type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from 'react';
import { href, go } from '../../app/route';
import { ApiError, endpoint, type Id, type Resource, request, titleOf } from '../../api/api';
import Dialog from '../../components/Dialog';
import Icon from '../../components/Icon';
import RecordSelect from '../../fields/widgets/RecordSelect';
import { t } from '../../lib/i18n';
import RowMenu from './RowMenu';
import { dropMove, isItem, keyStep, type Level, lines, type Move, stepMove, type TreeItem, type TreeNode, zoneAt, type Zone } from './tree';
import { segment } from '../../lib/ids.ts';

type Props = {
  resource: Resource;
  scope: string;
  /** Goes up when the records may have changed. */
  version: number;
  hidden: ReadonlySet<string>;
  onMoved: (message: string) => void;
  onError: (error: unknown) => void;
};

/** How close to the top or bottom of the window a drag scrolls the page. */
const EDGE = 60;
/** Levels indented; deeper ones line up, so names keep room on a phone. */
const INDENTS = 8;

type Drag = { id: Id; over?: { id: Id; zone: Zone } | 'top' };

export default function TreeView({ resource, scope, version, hidden, onMoved, onError }: Props) {
  const tree = resource.tree!;
  const [levels, setLevels] = useState<ReadonlyMap<string, Level>>(new Map());
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [focused, setFocused] = useState<Id>();
  const [drag, setDrag] = useState<Drag>();
  const [moving, setMoving] = useState<{ node: TreeNode; from: Id | null; to: string }>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  const table = useRef<HTMLTableElement>(null);
  // Answers for an earlier scope or version are dropped.
  const generation = useRef(0);

  /** Load the level under `parent`, `count` records of it or a few more. One that was empty may no longer be. */
  const load = async (parent: string, count = 1) => {
    const asked = generation.current;
    try {
      const rows: TreeNode[] = [];
      let more = true;
      while (more && rows.length < Math.max(count, 1)) {
        const params = new URLSearchParams({ parent, offset: String(rows.length), scope });
        const page = await request<Level>(`${endpoint(resource)}/tree?${params}`);
        rows.push(...page.rows);
        more = page.more;
      }
      if (asked === generation.current) setLevels((all) => new Map(all).set(parent, { rows, more }));
    } catch (error) {
      if (asked !== generation.current) return;
      // It's gone, or no longer theirs to see.
      if (parent && error instanceof ApiError && error.status === 404) {
        setOpen((all) => new Set([...all].filter((id) => id !== parent)));
      } else {
        onError(error);
      }
    }
  };

  useEffect(() => {
    generation.current += 1;
    for (const parent of ['', ...open]) void load(parent, levels.get(parent)?.rows.length);
  }, [scope, version]);

  const shown = lines(levels, open, hidden);
  const items = shown.filter(isItem);
  const current = items.some((item) => item.node.id === focused) ? focused : items[0]?.node.id;

  const toggle = (id: Id) => {
    const key = String(id);
    const next = new Set(open);
    if (!next.delete(key)) {
      next.add(key);
      void load(key, levels.get(key)?.rows.length);
    }
    setOpen(next);
  };
  const focus = (id: Id) => {
    setFocused(id);
    table.current?.querySelector<HTMLElement>(`[data-node="${CSS.escape(String(id))}"]`)?.focus();
  };

  const nameOf = (node: TreeNode) => titleOf(resource, node.id, node);
  const movable = (node: TreeNode) => tree.movable && (node._can ?? resource.can).update && !node._held_by;

  const send = async ({ id, ...move }: Move) => {
    const node = items.find((item) => item.node.id === id)?.node;
    if (busy || !node) return;
    setBusy(true);
    setFailure('');
    try {
      await request(`${endpoint(resource, id)}/move`, 'POST', { ...move, scope, _version: node._version });
      // Show where it went.
      if (move.parent !== null) setOpen((all) => new Set(all).add(String(move.parent)));
      onMoved(t('tree.moved'));
    } catch (error) {
      if (error instanceof ApiError && error.status !== 401) {
        setFailure(Object.values(error.fields)[0] ?? error.message);
        onMoved('');
      } else {
        onError(error);
      }
    } finally {
      setBusy(false);
    }
  };

  const keys = (event: KeyboardEvent<HTMLTableRowElement>, item: TreeItem) => {
    // The controls inside have keys of their own.
    if (event.target !== event.currentTarget) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      go(href(`${resource.name}/${segment(item.node.id)}`));
      return;
    }
    const step = keyStep(shown, item.node.id, event.key);
    if (!step) return;
    event.preventDefault();
    if ('focus' in step) focus(step.focus);
    else toggle(step.toggle);
  };

  const landing = (id: Id, x: number, y: number): Drag['over'] => {
    const under = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-node], [data-top]');
    if (!under) return;
    if (under.dataset.top !== undefined) return 'top';
    const target = items.find((item) => String(item.node.id) === under.dataset.node)?.node.id;
    if (target === undefined) return;
    const zone = zoneAt(y, under.getBoundingClientRect(), tree.ordered);
    return dropMove(shown, id, target, zone) ? { id: target, zone } : undefined;
  };
  const follow = (event: PointerEvent) => {
    if (!drag) return;
    const past = event.clientY < EDGE ? event.clientY - EDGE : Math.max(0, event.clientY - (window.innerHeight - EDGE));
    // The handle takes touches for itself, so the page wouldn't scroll on its own.
    if (past) window.scrollBy(0, past / 4);
    setDrag({ id: drag.id, over: landing(drag.id, event.clientX, event.clientY) });
  };
  const drop = () => {
    if (!drag?.over) return setDrag(undefined);
    const source = items.find((item) => item.node.id === drag.id);
    const move = drag.over === 'top'
      ? source && { id: drag.id, from: source.parent, parent: null }
      : dropMove(shown, drag.id, drag.over.id, drag.over.zone);
    setDrag(undefined);
    if (move) void send(move);
  };

  useEffect(() => {
    if (!drag) return;
    const cancel = (event: globalThis.KeyboardEvent) => event.key === 'Escape' && setDrag(undefined);
    window.addEventListener('keydown', cancel);
    return () => window.removeEventListener('keydown', cancel);
  }, [!drag]);

  const nested = !!drag && items.some((item) => item.node.id === drag.id && item.parent !== null);
  const marks: Record<Zone, string> = {
    before: 'shadow-[inset_0_2px_0_var(--color-brand-500)]',
    inside: 'bg-brand-50',
    after: 'shadow-[inset_0_-2px_0_var(--color-brand-500)]',
  };
  const field = resource.fields.find((one) => one.key === tree.parent)!;

  return (
    // Busy while dragging too, so an automatic refresh leaves the rows in place.
    <div aria-busy={busy || !!drag}>
      {failure && <p role="alert" className="px-3 pt-3 text-sm text-red-700">{failure}</p>}
      {levels.get('')?.rows.length === 0 ? (
        <p className="px-4 py-12 text-center text-slate-500">{t('list.empty')}</p>
      ) : (
        <table ref={table} role="treegrid" aria-label={resource.label} className="w-full text-sm">
          <tbody>
            {shown.map((line) => {
              const indent = { paddingInlineStart: `${Math.min(line.depth, INDENTS) * 1.25 + 0.5}rem` };
              if (!isItem(line)) {
                const under = line.under === null ? '' : String(line.under);
                return (
                  <tr key={`gap-${under}`} role="row" aria-level={line.depth + 1} className="border-b border-slate-100">
                    <td role="gridcell" colSpan={2} className="py-1 pe-3" style={indent}>
                      {line.more ? (
                        <button type="button" className="btn ms-8" onClick={() => void load(under, (levels.get(under)?.rows.length ?? 0) + 1)}>
                          {t('tree.show_more')}
                        </button>
                      ) : (
                        <span role="status" className="ms-8 text-slate-500">{t('app.loading')}</span>
                      )}
                    </td>
                  </tr>
                );
              }
              const { node, depth, open: expanded } = line;
              const name = nameOf(node);
              const over = drag?.over && drag.over !== 'top' && drag.over.id === node.id ? drag.over.zone : undefined;
              const tab = node.id === current ? 0 : -1;
              return (
                <tr
                  key={node.id}
                  role="row"
                  data-node={node.id}
                  aria-level={depth + 1}
                  aria-expanded={node.children > 0 ? expanded : undefined}
                  tabIndex={tab}
                  onFocus={() => setFocused(node.id)}
                  onKeyDown={(event) => keys(event, line)}
                  className={`border-b border-slate-100 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-brand-500 ${over ? marks[over] : 'hover:bg-slate-50'} ${drag?.id === node.id ? 'opacity-60' : ''}`}
                >
                  <td role="gridcell" className="w-full max-w-0 py-1 pe-2" style={indent}>
                    <div className="flex min-w-0 items-center gap-1">
                      {node.children > 0 ? (
                        <button type="button" tabIndex={-1} className="btn-icon shrink-0" aria-label={t(expanded ? 'tree.collapse' : 'tree.expand', { record: name })} onClick={() => toggle(node.id)}>
                          <span aria-hidden="true" className={expanded ? '' : 'rtl:rotate-180'}>{expanded ? '▾' : '▸'}</span>
                        </button>
                      ) : (
                        <span className="size-7 shrink-0 pointer-coarse:size-10" />
                      )}
                      <a href={href(`${resource.name}/${segment(node.id)}`)} tabIndex={tab} className="min-w-0 break-words font-medium text-brand-700 hover:underline">{name}</a>
                    </div>
                  </td>
                  <td role="gridcell" className="py-1 pe-2">
                    {movable(node) && (
                      <div className="flex items-center justify-end gap-1">
                        <span
                          aria-hidden="true"
                          title={t('tree.drag', { record: name })}
                          className={`btn-icon touch-none select-none ${drag ? 'cursor-grabbing' : 'cursor-grab'}`}
                          onPointerDown={(event) => {
                            if (busy || event.button !== 0) return;
                            event.preventDefault();
                            event.currentTarget.setPointerCapture(event.pointerId);
                            setDrag({ id: node.id });
                          }}
                          onPointerMove={follow}
                          onPointerUp={drop}
                          onPointerCancel={() => setDrag(undefined)}
                        >
                          <Icon name="grip" />
                        </span>
                        <RowMenu id={node.id} right shown tab={tab}>
                          <div className="flex flex-col items-stretch" onClick={(event) => event.currentTarget.closest<HTMLElement>('[popover]')?.hidePopover()}>
                            <button type="button" className="menu-item" disabled={busy} onClick={() => setMoving({ node, from: line.parent, to: String(line.parent ?? '') })}>
                              {t('tree.move_to')}
                            </button>
                            {tree.ordered && ([-1, 1] as const).map((by) => {
                              const move = stepMove(shown, node.id, by);
                              return (
                                <button key={by} type="button" className="menu-item" disabled={busy || !move} onClick={() => move && void send(move)}>
                                  {t(by < 0 ? 'tree.move_up' : 'tree.move_down')}
                                </button>
                              );
                            })}
                          </div>
                        </RowMenu>
                      </div>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      {nested && (
        <div data-top className={`sticky bottom-0 m-2 rounded-md bg-white border-2 border-dashed px-3 py-2 text-center text-sm ${drag.over === 'top' ? 'border-brand-500 bg-brand-50' : 'border-slate-300 text-slate-500'}`}>
          {t('tree.drop_top')}
        </div>
      )}
      {moving && (
        <Dialog
          title={t('tree.move_record', { record: nameOf(moving.node) })}
          submit={t('tree.move')}
          onCancel={() => setMoving(undefined)}
          onSubmit={() => {
            const { node, from, to } = moving;
            setMoving(undefined);
            if (to === String(from ?? '')) return;
            const parent = to === '' ? null : typeof node.id === 'number' && !isBig(to) ? Number(to) : to;
            void send({ id: node.id, from, parent });
          }}
        >
          <label className="block space-y-1">
            <span className="font-medium text-slate-700">{field.label}</span>
            <RecordSelect
              url={`${endpoint(resource)}/options/${tree.parent}?record=${encodeURIComponent(moving.node.id)}`}
              value={moving.to}
              onChange={(to) => setMoving((now) => now && { ...now, to })}
              none={t('tree.top_level')}
              className="input w-full"
              onError={onError}
            />
          </label>
        </Dialog>
      )}
    </div>
  );
}
