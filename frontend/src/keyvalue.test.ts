import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fromPairs, pairsText, toPairs } from './keyvalue.ts';

const plain = (rows: ReturnType<typeof toPairs>) => rows.map(({ key, value }) => [key, value]);

test('makes a row of each pair', () => {
  assert.deepEqual(plain(toPairs({ a: '1', b: '2' })), [['a', '1'], ['b', '2']]);
  assert.deepEqual(toPairs(null), []);
});

test('lists the fixed keys in their order, filled where there is a value', () => {
  assert.deepEqual(plain(toPairs({ size: 'L' }, ['color', 'size'])), [['color', ''], ['size', 'L']]);
});

test('sends the object the rows make', () => {
  const rows = toPairs({ a: '1', b: '2' });
  assert.deepEqual(fromPairs(rows), { a: '1', b: '2' });
  rows[1].value = '3';
  assert.deepEqual(fromPairs(rows), { a: '1', b: '3' });
});

test('leaves out a row not yet filled in', () => {
  const rows = [...toPairs({ a: '1' }), ...toPairs({ '': '' })];
  assert.deepEqual(fromPairs(rows), { a: '1' });
});

test('sends the rows themselves when they cannot make an object', () => {
  const twice = [...toPairs({ a: '1' }), ...toPairs({ a: '2' })];
  assert.deepEqual(fromPairs(twice), [['a', '1'], ['a', '2']]);
  const nameless = toPairs({ '': 'x' });
  assert.deepEqual(fromPairs(nameless), [['', 'x']]);
});

test('keeps every fixed key, empty or not', () => {
  assert.deepEqual(fromPairs(toPairs({}, ['color', 'size']), ['color', 'size']), { color: '', size: '' });
});

test('reads as a line', () => {
  assert.equal(pairsText({ a: '1', b: '2' }), 'a: 1; b: 2');
  assert.equal(pairsText(null), '');
});
