import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { List } from '../../api/api';
import { cursorFor, loadPages } from './cursor.ts';

const page = (next?: string | null): List => ({
  rows: [], total: null, total_pages: null, page: 1, more: !!next,
  ...(next === undefined ? {} : { cursors: { next, previous: null } }),
});

test('a cursor is dropped once the list is another one', () => {
  assert.equal(cursorFor({ cursor: 'a', list: 'sort=name' }, 'sort=name'), 'a');
  assert.equal(cursorFor({ cursor: 'a', list: 'sort=name' }, 'sort=price'), '');
  assert.equal(cursorFor({ cursor: 'a' }, 'sort=price'), 'a');
});

test('pages found by cursor are fetched one after another', async () => {
  const asked: [number, string][] = [];
  const got = await loadPages([], 5, async (number, cursor) => {
    asked.push([number, cursor]);
    return page(number < 3 ? `c${number}` : null);
  });
  assert.equal(got.length, 3);
  assert.deepEqual(asked, [[1, ''], [2, 'c1'], [3, 'c2']]);
});

test('pages already held are not fetched again', async () => {
  const asked: [number, string][] = [];
  const fetch = async (number: number, cursor: string) => {
    asked.push([number, cursor]);
    return page(`c${number}`);
  };
  await loadPages([page('c1'), page('c2')], 3, fetch);
  assert.deepEqual(asked, [[3, 'c2']]);
});

test('numbered pages are asked for by number', async () => {
  const asked: [number, string][] = [];
  const got = await loadPages([], 3, async (number, cursor) => {
    asked.push([number, cursor]);
    return page();
  });
  assert.equal(got.length, 3);
  assert.deepEqual(asked, [[1, ''], [2, ''], [3, '']]);
});
