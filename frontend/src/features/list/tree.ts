import type { Id, Row } from '../../api/api';

/** A record as the tree draws it, with how many are right below it. */
export type TreeNode = Row & { children: number };
/** The records under one parent that have been loaded. */
export type Level = { rows: TreeNode[]; more: boolean };
/** Loaded levels by parent id; `''` is the top. */
export type Levels = ReadonlyMap<string, Level>;

/** A row of the tree as shown, top to bottom. */
export type TreeItem = { node: TreeNode; depth: number; parent: Id | null; open: boolean };
/** The end of a level that has more to load, or one still on its way. */
export type TreeGap = { under: Id | null; depth: number; more: boolean };
export type TreeLine = TreeItem | TreeGap;

export const isItem = (line: TreeLine): line is TreeItem => 'node' in line;

export function lines(levels: Levels, open: ReadonlySet<string>, hidden?: ReadonlySet<string>): TreeLine[] {
  const out: TreeLine[] = [];
  const seen = new Set<string>();
  const add = (under: Id | null, depth: number) => {
    const level = levels.get(under === null ? '' : String(under));
    if (!level) {
      out.push({ under, depth, more: false });
      return;
    }
    for (const node of level.rows) {
      const key = String(node.id);
      // A record that moved may still be in the level it left.
      if (seen.has(key) || hidden?.has(key)) continue;
      seen.add(key);
      const shown = open.has(key) && node.children > 0;
      out.push({ node, depth, parent: under, open: shown });
      if (shown) add(node.id, depth + 1);
    }
    if (level.more) out.push({ under, depth, more: true });
  };
  add(null, 0);
  return out;
}

/** What to send to move a record. */
export type Move = { id: Id; parent: Id | null; from: Id | null; before?: Id; after?: Id };
/** Where on a row the pointer is: above it, on it, or below it. */
export type Zone = 'before' | 'inside' | 'after';

/** The zone at `y` of a row; without an order to keep, all of it is `inside`. */
export function zoneAt(y: number, box: { top: number; bottom: number }, ordered: boolean): Zone {
  if (!ordered) return 'inside';
  const part = (y - box.top) / (box.bottom - box.top);
  return part < 0.25 ? 'before' : part > 0.75 ? 'after' : 'inside';
}

const itemsOf = (all: TreeLine[]) => all.filter(isItem);

const siblings = (items: TreeItem[], parent: Id | null) => items.filter((item) => item.parent === parent);

/** The move that drops `dragged` on `target`, if it changes anything and makes no circle. */
export function dropMove(all: TreeLine[], dragged: Id, target: Id, zone: Zone): Move | undefined {
  const items = itemsOf(all);
  const at = items.findIndex((item) => item.node.id === dragged);
  const onto = items.findIndex((item) => item.node.id === target);
  if (at < 0 || onto < 0) return;
  // Itself and what's shown below it.
  let end = at + 1;
  while (end < items.length && items[end].depth > items[at].depth) end += 1;
  if (onto >= at && onto < end) return;
  const source = items[at];
  const { node, parent, open } = items[onto];
  const move = { id: dragged, from: source.parent };
  if (zone === 'inside') return node.id === source.parent ? undefined : { ...move, parent: node.id };
  // Just below an open record is above its first child.
  if (zone === 'after' && open) {
    const first = siblings(items, node.id).find((item) => item.node.id !== dragged);
    if (first) {
      if (source.parent === node.id && siblings(items, node.id)[0].node.id === dragged) return;
      return { ...move, parent: node.id, before: first.node.id };
    }
  }
  const level = siblings(items, parent);
  const from = level.indexOf(source);
  const to = level.indexOf(items[onto]);
  if (from >= 0 && (zone === 'before' ? to === from + 1 : to === from - 1)) return;
  return { ...move, parent, [zone]: node.id };
}

/** The move one place up or down among the records sharing a parent. */
export function stepMove(all: TreeLine[], id: Id, by: -1 | 1): Move | undefined {
  const items = itemsOf(all);
  const item = items.find((one) => one.node.id === id);
  if (!item) return;
  const level = siblings(items, item.parent);
  const other = level[level.indexOf(item) + by];
  if (!other) return;
  const anchor = by < 0 ? { before: other.node.id } : { after: other.node.id };
  return { id, parent: item.parent, from: item.parent, ...anchor };
}

/** What an arrow, Home or End key does with the row of `id`. */
export function keyStep(all: TreeLine[], id: Id, key: string): { focus: Id } | { toggle: Id } | undefined {
  const items = itemsOf(all);
  const at = items.findIndex((item) => item.node.id === id);
  if (at < 0) return;
  const item = items[at];
  const focus = (other?: TreeItem) => (other ? { focus: other.node.id } : undefined);
  switch (key) {
    case 'ArrowDown': return focus(items[at + 1]);
    case 'ArrowUp': return focus(items[at - 1]);
    case 'Home': return focus(items[0]);
    case 'End': return focus(items[items.length - 1]);
    case 'ArrowRight':
      if (item.node.children === 0) return;
      return item.open ? focus(items[at + 1]) : { toggle: id };
    case 'ArrowLeft':
      return item.open ? { toggle: id } : focus(items.find((other) => other.node.id === item.parent));
  }
}
