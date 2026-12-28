import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dropMove, isItem, keyStep, lines, stepMove, zoneAt, type Level, type TreeNode } from './tree.ts';

const node = (id: number, children = 0) => ({ id, children }) as TreeNode;
const level = (...rows: TreeNode[]): Level => ({ rows, more: false });
// 1 (3, 4), 2
const levels = new Map([
  ['', level(node(1, 2), node(2))],
  ['1', level(node(3), node(4))],
]);
const open = lines(levels, new Set(['1']));
const closed = lines(levels, new Set());

test('rows come in tree order, open ones with what is below them', () => {
  assert.deepEqual(open.filter(isItem).map((i) => [i.node.id, i.depth, i.parent]), [[1, 0, null], [3, 1, 1], [4, 1, 1], [2, 0, null]]);
  assert.equal(closed.length, 2);
  assert.equal(lines(levels, new Set(['1']), new Set(['3'])).length, 3);
  // Still loading, and with more to load.
  assert.deepEqual(lines(new Map(), new Set()), [{ under: null, depth: 0, more: false }]);
  assert.equal(lines(new Map([['', { rows: [node(1)], more: true }]]), new Set()).length, 2);
});

test('the top, middle and bottom of a row are different places when there is an order', () => {
  const box = { top: 0, bottom: 40 };
  assert.deepEqual([2, 20, 38].map((y) => zoneAt(y, box, true)), ['before', 'inside', 'after']);
  assert.equal(zoneAt(2, box, false), 'inside');
});

test('a drop says where the record goes', () => {
  assert.deepEqual(dropMove(open, 2, 1, 'inside'), { id: 2, from: null, parent: 1 });
  assert.deepEqual(dropMove(open, 2, 4, 'before'), { id: 2, from: null, parent: 1, before: 4 });
  assert.deepEqual(dropMove(open, 3, 2, 'after'), { id: 3, from: 1, parent: null, after: 2 });
  // Below an open record means above its first child.
  assert.deepEqual(dropMove(open, 2, 1, 'after'), { id: 2, from: null, parent: 1, before: 3 });
});

test('a drop that changes nothing or makes a circle is refused', () => {
  assert.equal(dropMove(open, 1, 1, 'inside'), undefined);
  assert.equal(dropMove(open, 1, 3, 'inside'), undefined);
  assert.equal(dropMove(open, 1, 4, 'after'), undefined);
  assert.equal(dropMove(open, 3, 1, 'inside'), undefined);
  assert.equal(dropMove(open, 3, 4, 'before'), undefined);
  assert.equal(dropMove(open, 4, 3, 'after'), undefined);
  assert.equal(dropMove(open, 3, 1, 'after'), undefined);
  assert.equal(dropMove(closed, 1, 2, 'before'), undefined);
});

test('a step goes past the neighbour with the same parent', () => {
  assert.deepEqual(stepMove(open, 4, -1), { id: 4, parent: 1, from: 1, before: 3 });
  assert.deepEqual(stepMove(open, 1, 1), { id: 1, parent: null, from: null, after: 2 });
  assert.equal(stepMove(open, 3, -1), undefined);
  assert.equal(stepMove(open, 2, 1), undefined);
});

test('arrow keys walk the tree, open and close it', () => {
  assert.deepEqual(keyStep(open, 1, 'ArrowDown'), { focus: 3 });
  assert.deepEqual(keyStep(open, 1, 'ArrowRight'), { focus: 3 });
  assert.deepEqual(keyStep(closed, 1, 'ArrowRight'), { toggle: 1 });
  assert.deepEqual(keyStep(open, 1, 'ArrowLeft'), { toggle: 1 });
  assert.deepEqual(keyStep(open, 4, 'ArrowLeft'), { focus: 1 });
  assert.deepEqual(keyStep(open, 4, 'End'), { focus: 2 });
  assert.equal(keyStep(open, 2, 'ArrowRight'), undefined);
});
