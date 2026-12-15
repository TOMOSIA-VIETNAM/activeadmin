import assert from 'node:assert/strict';
import { test } from 'node:test';
import { key, shown } from './calloutList.ts';

const make = (id: string, extra = {}) => ({ id, tone: 'info', text: id, link: null, dismissible: false, on_record: false, ...extra });
const all = [make('a'), make('b', { dismissible: true }), make('c', { on_record: true })] as never[];
const ids = (list: { id: string }[]) => list.map((c) => c.id);

test('shows what is not bound to a record, above a list', () => {
  assert.deepEqual(ids(shown(all, 'products', [])), ['a', 'b']);
});

test('shows a record\'s own callouts on its page, and only those that hold', () => {
  assert.deepEqual(ids(shown(all, 'products', [], ['c'])), ['a', 'b', 'c']);
  assert.deepEqual(ids(shown(all, 'products', [], [])), ['a', 'b']);
});

test('hides what the user closed, where they closed it', () => {
  const closed = [key('products', { id: 'b' })];
  assert.deepEqual(ids(shown(all, 'products', closed)), ['a']);
  assert.deepEqual(ids(shown(all, 'orders', closed)), ['a', 'b']);
});

test('a callout that cannot be closed is not hidden by a stale mark', () => {
  assert.deepEqual(ids(shown(all, 'p', [key('p', { id: 'a' })])), ['a', 'b']);
});
