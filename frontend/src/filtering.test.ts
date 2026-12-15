import assert from 'node:assert/strict';
import { test } from 'node:test';
import { appliedCount, changed, toggled } from './filtering.ts';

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
