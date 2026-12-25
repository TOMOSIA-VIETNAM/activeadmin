import assert from 'node:assert/strict';
import { test } from 'node:test';
import { around, movedUp, type Trail } from './browse.ts';

// Seven records in pages of three.
const trail = (page: number, ids: number[]): Trail => ({ query: '', address: '', page, perPage: 3, total: 7, more: page < 3, ids });

test('a record knows its place and its neighbours', () => {
  assert.deepEqual(around(trail(2, [4, 5, 6]), '5'), { position: 5, before: { id: 4 }, after: { id: 6 } });
});

test('at the edge of a page, the next page is to be looked at', () => {
  assert.deepEqual(around(trail(2, [4, 5, 6]), '4')?.before, { page: 1 });
  // The same page first: others may have moved up into it.
  assert.deepEqual(around(trail(2, [4, 5, 6]), '6')?.after, { page: 2 });
});

test('there is nothing before the first or after the last', () => {
  assert.equal(around(trail(1, [1, 2, 3]), '1')?.before, undefined);
  assert.equal(around(trail(3, [7]), '7')?.after, undefined);
});

test('an uncounted list still says whether a next page follows', () => {
  const uncounted = { ...trail(1, [1, 2, 3]), total: null };
  assert.deepEqual(around(uncounted, '3')?.after, { page: 1 });
  assert.equal(around({ ...uncounted, more: false }, '3')?.after, undefined);
});

test('a record that is not on the remembered page has no place', () => {
  assert.equal(around(trail(1, [1, 2, 3]), '9'), undefined);
});

test('after a record stays, the one following it comes next', () => {
  assert.equal(movedUp(trail(1, [1, 2, 3]), '3', [1, 2, 3, 4]), 4);
  assert.equal(movedUp(trail(1, [1, 2, 3]), '3', [1, 2, 3]), undefined);
  // Not one that has since turned up ahead of it.
  assert.equal(movedUp(trail(1, [1, 2, 3]), '3', [8, 2, 3]), undefined);
});

test('after a record leaves the list, the first one moved up comes next', () => {
  assert.equal(movedUp(trail(1, [1, 2, 3]), '3', [4, 5, 6]), 4);
  assert.equal(movedUp(trail(1, [1, 2, 3]), '3', [1, 2, 4]), 4);
  assert.equal(movedUp(trail(1, [1, 2, 3]), '3', [1, 2]), undefined);
});

test('a list paged by cursor gives no position, and says where to look', () => {
  const paged = { ...trail(1, [4, 5, 6]), total: null, cursors: { next: 'n', previous: 'p' } };
  assert.deepEqual(around(paged, '5'), { position: undefined, before: { id: 4 }, after: { id: 6 } });
  assert.deepEqual(around(paged, '4')?.before, { cursor: 'p' });
  assert.deepEqual(around(paged, '6')?.after, { cursor: 'n' });
  assert.equal(around({ ...paged, cursors: { next: null, previous: null } }, '6')?.after, undefined);
});
