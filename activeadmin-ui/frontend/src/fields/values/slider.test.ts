import assert from 'node:assert/strict';
import { test } from 'node:test';

import { endsOf, moved, rangeText } from './slider.ts';

const slider = { min: 0, max: 100 };

test('holds the ends it was given, or the whole slider', () => {
  assert.deepEqual(endsOf([20, 80], slider), [20, 80]);
  assert.deepEqual(endsOf(['20', '80'], slider), [20, 80]);
  assert.deepEqual(endsOf(null, slider), [0, 100]);
  assert.deepEqual(endsOf([1], slider), [0, 100]);
  assert.deepEqual(endsOf(['a', 'b'], slider), [0, 100]);
});

test('pushes the other handle along rather than passing it', () => {
  assert.deepEqual(moved([20, 80], 'low', 50), [50, 80]);
  assert.deepEqual(moved([20, 80], 'low', 90), [90, 90]);
  assert.deepEqual(moved([20, 80], 'high', 10), [10, 10]);
  assert.deepEqual(moved([20, 80], 'high', 60), [20, 60]);
});

test('reads as two figures', () => {
  assert.equal(rangeText([100, 500]), '100 – 500');
  assert.equal(rangeText(null), '');
});
