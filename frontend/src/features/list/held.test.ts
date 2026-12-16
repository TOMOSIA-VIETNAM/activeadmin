import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { List } from '../../api/api.ts';
import { withoutHeld } from './held.ts';

const page = (ids: (string | number)[], total: number | null): List =>
  ({ rows: ids.map((id) => ({ id })), total, page: 1, total_pages: 1, more: false }) as unknown as List;

test('rows held back to be deleted are left out and not counted', () => {
  const shown = withoutHeld(page([1, 2, 3], 3), new Set(['2']))!;
  assert.deepEqual(shown.rows.map((r) => r.id), [1, 3]);
  assert.equal(shown.total, 2);
});

test('a page is left as it is when nothing on it is held', () => {
  const loaded = page([1, 2], 2);
  assert.equal(withoutHeld(loaded, new Set()), loaded);
  assert.equal(withoutHeld(loaded, new Set(['9'])), loaded);
  assert.equal(withoutHeld(undefined, new Set(['1'])), undefined);
});

test('an uncounted list stays uncounted, and a count does not go below nothing', () => {
  assert.equal(withoutHeld(page([1], null), new Set(['1']))!.total, null);
  assert.equal(withoutHeld(page([1, 2], 1), new Set(['1', '2']))!.total, 0);
});
