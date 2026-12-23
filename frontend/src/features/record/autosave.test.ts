import assert from 'node:assert/strict';
import { test } from 'node:test';

import { absorbed, movedOn, newSession, outdated, pending, same, retryAfter } from './autosave.ts';

test('undoing what was typed is no change', () => {
  assert.equal(same(''), same(null));
  assert.equal(same([2, 1]), same([1, 2]));
  assert.notEqual(same([{ name: 'a' }]), same([{ name: 'b' }]));
  assert.notEqual(same([{ n: 1 }, { n: 2 }]), same([{ n: 2 }, { n: 1 }]));
});

test('only the changed fields that save by themselves are pending', () => {
  const body = { name: 'New', price: 1, password: 'x', note: '' };
  const baseline = { name: 'Old', price: 1, note: null };
  assert.deepEqual(pending(body, baseline, ['name', 'price', 'note']), { name: 'New' });
  assert.deepEqual(pending({}, baseline, ['name']), {});
});

test('what was typed during a save stays, and is still pending', () => {
  const baseline = { name: 'Old', slug: 'old', note: 'a', _version: 1 };
  const values = { name: 'Newer', slug: 'old', note: 'typed', _version: 1 };
  const next = absorbed(values, baseline, { name: 'New ' }, { name: 'New', slug: 'new', note: 'b', _version: 2 },
    ['name', 'slug', 'note']);
  // Sent keys keep what's typed; an untouched one takes what the server set.
  assert.deepEqual(next.values, { name: 'Newer', slug: 'new', note: 'typed', _version: 2 });
  assert.deepEqual(next.baseline, { name: 'New ', slug: 'new', note: 'a', _version: 2 });
  assert.deepEqual(pending(next.values, next.baseline, ['name', 'slug', 'note']), { name: 'Newer', note: 'typed' });
});

test('a field that became locked takes what is stored', () => {
  const next = absorbed({ name: 'typed' }, { name: 'a' }, {}, { name: 'stored' }, ['name'], ['name']);
  assert.deepEqual(next.values, { name: 'stored' });
});

test('a session id is one the server accepts', () => {
  assert.match(newSession(), /^[0-9a-f]{32}$/);
  assert.notEqual(newSession(), newSession());
});

test('an error goes once its field is saved or put back', () => {
  const errors = { name: 'blank', 'items.0.n': 'bad', password: 'short' };
  // The name was typed back as it was, and nothing else is waiting.
  assert.deepEqual(outdated(errors, ['name'], []), { 'items.0.n': 'bad', password: 'short' });
  // Only the price is left to save once the name is restored.
  assert.deepEqual(outdated(errors, ['name', 'price', 'items'], ['price', 'items']),
    { 'items.0.n': 'bad', password: 'short' });
  assert.equal(outdated(errors, ['price'], []), errors);
});

test('a record has moved on by its version, or else by what it holds', () => {
  assert.equal(movedOn({ _version: 2, name: 'a' }, { _version: 1 }, {}, ['name']), true);
  assert.equal(movedOn({ _version: 1, name: 'b' }, { _version: 1 }, { name: 'a' }, ['name']), false);
  assert.equal(movedOn({ name: 'b' }, { name: 'mine' }, { name: 'a' }, ['name']), true);
  assert.equal(movedOn({ name: 'a' }, { name: 'mine' }, { name: 'a' }, ['name']), false);
});

test('a save that failed in passing is tried again, less and less often', () => {
  assert.equal(retryAfter(500, 0), 500);
  assert.equal(retryAfter(500, 1), 4000);
  assert.equal(retryAfter(500, 2), 8000);
  assert.equal(retryAfter(500, 20), 60_000);
});
