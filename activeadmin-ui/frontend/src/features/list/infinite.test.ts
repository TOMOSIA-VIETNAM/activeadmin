import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { List as Page } from '../../api/api';
import { heldPages, joinPages } from './infinite.ts';

const page = (n: number, ids: string[], more: boolean): Page => ({
  rows: ids.map((id) => ({ id })),
  page: n,
  per_page: 2,
  total: 5,
  total_pages: 3,
  more,
}) as unknown as Page;

test('joins rows in order and takes the rest from the last page', () => {
  const joined = joinPages([page(1, ['1', '2'], true), page(2, ['3', '4'], true), page(3, ['5'], false)]);
  assert.deepEqual(joined.rows.map((row) => row.id), ['1', '2', '3', '4', '5']);
  assert.equal(joined.page, 3);
  assert.equal(joined.more, false);
});

test('keeps the pages before the one asked for, only for the same list', () => {
  const grown = { key: 'q=a', pages: [page(1, ['1'], true), page(2, ['2'], true)] };
  assert.equal(heldPages(grown, 'q=a', 3).length, 2);
  assert.equal(heldPages(grown, 'q=a', 2).length, 1);
  assert.equal(heldPages(grown, 'q=b', 3).length, 0);
  assert.equal(heldPages(undefined, 'q=a', 3).length, 0);
});
