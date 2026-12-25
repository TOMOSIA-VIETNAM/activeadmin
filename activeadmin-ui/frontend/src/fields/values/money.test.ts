import assert from 'node:assert/strict';
import { test } from 'node:test';

import { showMoney, toMajor, toUnits } from './money.ts';

test('writes units with their decimals', () => {
  assert.equal(toMajor(1250, 2), '12.50');
  assert.equal(toMajor(5, 2), '0.05');
  assert.equal(toMajor(-5, 2), '-0.05');
  assert.equal(toMajor(150000, 0), '150000');
});

test('reads what is typed without rounding', () => {
  assert.equal(toUnits('12.5', 2), 1250);
  assert.equal(toUnits(' 0.29 ', 2), 29);
  assert.equal(toUnits('-3.', 2), -300);
  assert.equal(toUnits('150000', 0), 150000);
});

test('refuses what could be read two ways, or is too precise', () => {
  for (const bad of ['12,50', '1.234', 'ten', '', '1e3', '99999999999999999']) {
    assert.equal(toUnits(bad, 2), undefined, bad);
  }
  assert.equal(toUnits('1.5', 0), undefined);
});

test('shows money in the language asked for', () => {
  assert.equal(showMoney(1250, 'USD', 2, 'en-US'), '$12.50');
});

test('keeps every digit of a big amount', () => {
  assert.equal(toUnits('90071992547409.93', 2), '9007199254740993');
  assert.equal(toMajor('-9007199254740993', 2), '-90071992547409.93');
  assert.equal(showMoney('9007199254740993', 'USD', 2, 'en-US'), '$90,071,992,547,409.93');
});
