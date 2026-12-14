import assert from 'node:assert/strict';
import { test } from 'node:test';
import { changed, toggled } from './filtering.ts';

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
