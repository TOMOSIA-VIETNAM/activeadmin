import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Row } from '../../api/api';
import { everyRow, MAX_PICKED, pick, refresh, span } from './selection.ts';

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

/** A list of `pages`, noting which were asked for. */
const paged = (pages: Row[][], asked: number[] = []) => async (number: number) => {
  asked.push(number);
  return { rows: pages[number - 1] ?? [], total: null, page: number, total_pages: null, more: number < pages.length };
};

test('every row is gathered page by page, once each', async () => {
  const asked: number[] = [];
  const all = await everyRow(paged([[row(1), row(2)], [row(2), row(3)]], asked));
  assert.deepEqual(ids(all), [1, 2, 3]);
  assert.deepEqual(asked, [1, 2]);
});

test('gathering stops once there are too many to act on', async () => {
  const asked: number[] = [];
  const many = Array.from({ length: MAX_PICKED + 1 }, (_, i) => row(i));
  await everyRow(paged([many, [row(9999)]], asked));
  assert.deepEqual(asked, [1]);
});

test('rows paged by cursor are gathered by following it', async () => {
  const asked: (string | undefined)[] = [];
  const all = await everyRow(async (number, cursor) => {
    asked.push(cursor);
    const next = number < 3 ? `c${number}` : null;
    return { rows: [row(number)], total: null, total_pages: null, page: 1, more: !!next, cursors: { next, previous: null } };
  });
  assert.deepEqual(ids(all), [1, 2, 3]);
  assert.deepEqual(asked, [undefined, 'c1', 'c2']);
});
