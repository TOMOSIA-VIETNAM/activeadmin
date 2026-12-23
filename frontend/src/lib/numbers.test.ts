import assert from 'node:assert/strict';
import { test } from 'node:test';

import { isBig, showNumber } from './numbers.ts';

test('tells the numbers JavaScript would round', () => {
  assert.equal(isBig('9007199254740993'), true);
  assert.equal(isBig('-9223372036854775808'), true);
  for (const other of ['9007199254740991', '42', '0000000000000042', '9007199254740993.5', 9007199254740992]) {
    assert.equal(isBig(other), false, String(other));
  }
});

test('writes every digit', () => {
  assert.equal(showNumber('9007199254740993', 'en-US'), '9,007,199,254,740,993');
  assert.equal(showNumber(1250.5, 'en-US'), '1,250.5');
});
