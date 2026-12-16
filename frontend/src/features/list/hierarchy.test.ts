import assert from 'node:assert/strict';
import { test } from 'node:test';

import { nameOf, trail } from './hierarchy.ts';

test('goes back up through each part', () => {
  assert.deepEqual(trail(''), []);
  assert.deepEqual(trail('2026'), ['2026']);
  assert.deepEqual(trail('2026-03-15'), ['2026', '2026-03', '2026-03-15']);
});

test('names a year, a month and a day', () => {
  assert.equal(nameOf('2026', 'en'), '2026');
  assert.equal(nameOf('2026-03', 'en'), 'March');
  assert.equal(nameOf('2026-03', 'vi'), 'Tháng 3');
  assert.equal(nameOf('2026-03-05', 'en'), '5');
});
