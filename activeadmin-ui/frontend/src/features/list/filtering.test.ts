import assert from 'node:assert/strict';
import { test } from 'node:test';
import { appliedCount, changed, isShown, noted, shownOnly, toggled, waitsOf } from './filtering.ts';

test('the filters button counts active ranges once and skips cleared filters', () => {
  assert.equal(appliedCount({ status: 'draft', 'price.from': '0', 'price.to': '10', active: '' }), 2);
  assert.equal(appliedCount({ 'price.from': '', 'price.to': '10' }), 1);
  assert.equal(appliedCount({ status: '', 'price.to': '' }), 0);
});

test('picks are kept in the order of the options', () => {
  const options = ['draft', 'published', 'gone'];
  assert.equal(toggled('', 'gone', options), 'gone');
  assert.equal(toggled('gone', 'draft', options), 'draft,gone');
  assert.equal(toggled('draft,gone', 'gone', options), 'draft');
  assert.equal(toggled('draft', 'draft', options), '');
});

test('only what differs from the usual filters is noted', () => {
  const usual = { status: 'draft' };
  assert.deepEqual(changed({ status: 'draft' }, usual), []);
  assert.deepEqual(changed({ status: 'draft', active: 'true' }, usual), [['active', 'true']]);
  // A usual filter that was emptied, so that it isn't put back.
  assert.deepEqual(changed({}, usual), [['status', '']]);
  assert.deepEqual(changed({ active: '' }, {}), []);
});

test('a filter that waits is shown while the other holds one of its values', () => {
  const waits = waitsOf([], [{ key: 'reason', when: { key: 'status', values: ['refunded'] } }, { key: 'status', when: null, many: true }]);
  assert.deepEqual(Object.keys(waits), ['reason']);
  assert.equal(isShown(waits, 'status', {}), true);
  assert.equal(isShown(waits, 'reason', {}), false);
  assert.equal(isShown(waits, 'reason', { status: 'draft' }), false);
  assert.equal(isShown(waits, 'reason', { status: 'refunded' }), true);
  // Of several picked, any will do.
  assert.equal(isShown(waits, 'reason', { status: 'draft,refunded' }), true);
});

test('what a hidden filter was set to is left out, ranges and chains too', () => {
  const waits = waitsOf(
    [{ key: 'price', filter_when: { key: 'kind', values: ['a'] } }],
    [{ key: 'note', when: { key: 'price', values: ['1'] } }],
  );
  assert.deepEqual(shownOnly(waits, { kind: 'a', 'price.from': '5' }), { kind: 'a', 'price.from': '5' });
  assert.deepEqual(shownOnly(waits, { kind: 'b', 'price.from': '5', 'price.to': '9' }), { kind: 'b' });
  // `note` waits on `price`, which is itself hidden, so its value counts for nothing.
  assert.deepEqual(shownOnly(waits, { kind: 'b', price: '1', note: 'x' }), { kind: 'b' });
  assert.deepEqual(shownOnly(waits, { kind: 'a', price: '1', note: 'x' }), { kind: 'a', price: '1', note: 'x' });
});

test('a comma is part of the value of a filter that takes one', () => {
  const waits = waitsOf([], [{ key: 'reason', when: { key: 'place', values: ['a'] } }, { key: 'place', when: null }]);
  assert.equal(isShown(waits, 'reason', { place: 'a,b' }), false);
  assert.equal(isShown(waits, 'reason', { place: 'a' }), true);
});

test('the address says nothing of a hidden filter, not even that it was emptied', () => {
  const waits = waitsOf([], [{ key: 'reason', when: { key: 'status', values: ['refunded'] } }]);
  const usual = { status: 'refunded', reason: 'late' };
  assert.deepEqual(noted(waits, { status: 'draft' }, usual), [['status', 'draft']]);
  // Shown and emptied: said, so that the usual value isn't put back.
  assert.deepEqual(noted(waits, { status: 'refunded' }, usual), [['reason', '']]);
});
