import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Row } from './api';
import { pick, refresh, span } from './selection.ts';

const row = (id: number, name = ''): Row => ({ id, name }) as Row;
const ids = (rows: Row[]) => rows.map((r) => r.id);
const page = [row(1), row(2), row(3), row(4)];

test('picking keeps what was picked elsewhere', () => {
  const picked = pick([row(9)], [page[0], page[1]], true);
  assert.deepEqual(ids(picked), [9, 1, 2]);
  assert.deepEqual(ids(pick(picked, [page[0]], false)), [9, 2]);
  // Unpicking a whole page leaves the other pages.
  assert.deepEqual(ids(pick(picked, page, false)), [9]);
});

test('picking again does not pick twice', () => {
  assert.deepEqual(ids(pick([page[1]], page, true)), [1, 2, 3, 4]);
});

test('a span runs either way between two rows', () => {
  assert.deepEqual(ids(span(page, 2, 4)), [2, 3, 4]);
  assert.deepEqual(ids(span(page, 4, 2)), [2, 3, 4]);
  assert.deepEqual(ids(span(page, 3, 3)), [3]);
});

test('without a start on this page, a span is the clicked row', () => {
  assert.deepEqual(ids(span(page, undefined, 3)), [3]);
  assert.deepEqual(ids(span(page, 9, 3)), [3]);
  assert.deepEqual(ids(span(page, 1, 9)), []);
});

test('a reload updates the picks it has and keeps the rest', () => {
  const picked = refresh([row(1, 'old'), row(9, 'elsewhere')], [row(1, 'new'), row(2)]);
  assert.deepEqual(picked, [row(1, 'new'), row(9, 'elsewhere')]);
});
