import assert from 'node:assert/strict';
import { test } from 'node:test';

import { percent } from './progress.ts';

test('a bar is the share of where it is full', () => {
  assert.equal(percent(25, 100), 25);
  assert.equal(percent(20000, 50000), 40);
  assert.equal(percent(0, 100), 0);
});

test('a value past either end is held to it', () => {
  assert.equal(percent(150, 100), 100);
  assert.equal(percent(-5, 100), 0);
});

test('nothing sensible to show gives an empty bar', () => {
  assert.equal(percent(Number.NaN, 100), 0);
  assert.equal(percent(5, 0), 0);
});
