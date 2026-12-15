import assert from 'node:assert/strict';
import { test } from 'node:test';

import { isStacked, spanOf } from './layout.ts';

test('a field takes the whole row unless it says otherwise', () => {
  assert.equal(spanOf({}), 'sm:col-span-6');
  assert.equal(spanOf({ width: 'half' }), 'sm:col-span-3');
  assert.equal(spanOf({ width: 'third' }), 'sm:col-span-2');
  assert.equal(spanOf({ width: 'two_thirds' }), 'sm:col-span-4');
});

test('a label goes above a field that is narrower than a row, or asks for it', () => {
  assert.equal(isStacked({}), false);
  assert.equal(isStacked({ width: 'full' }), false);
  assert.equal(isStacked({ width: 'half' }), true);
  assert.equal(isStacked({ stacked: true }), true);
});
