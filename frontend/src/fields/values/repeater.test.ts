import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Field } from '../../api/api.ts';
import { blankItem, titleOf, errorKey, fromItems, hasItemErrors, itemsText, move, toItems, withoutItemErrors } from './repeater.ts';

const field = (key: string, extra: Partial<Field> = {}) => ({ key, kind: 'text', ...extra }) as Field;

test('items come from the objects in a value, in order', () => {
  const items = toItems([{ a: 1 }, 'x', null, { a: 2 }]);
  assert.deepEqual(fromItems(items), [{ a: 1 }, { a: 2 }]);
  assert.deepEqual(toItems(null), []);
  assert.deepEqual(toItems({ a: 1 }), []);
});

test('items keep an identity of their own while they move', () => {
  const [a, b] = toItems([{ n: 'a' }, { n: 'b' }]);
  assert.notEqual(a.id, b.id);
  assert.equal(move([a, b], 0, 1)[0].id, b.id);
});

test('an item starts blank, with defaults, and an unticked box', () => {
  const blank = blankItem([field('label'), field('on', { kind: 'boolean' }), field('kind', { default: 'page' })]);
  assert.deepEqual(blank.data, { label: '', on: false, kind: 'page' });
});

test('moving puts the item where asked and leaves the rest in order', () => {
  assert.deepEqual(move([1, 2, 3, 4], 0, 2), [2, 3, 1, 4]);
  assert.deepEqual(move([1, 2, 3, 4], 3, 0), [4, 1, 2, 3]);
  assert.deepEqual(move([1, 2], 1, 1), [1, 2]);
  assert.deepEqual(move([1, 2], 0, 5), [1, 2]);
  assert.deepEqual(move([1, 2], -1, 0), [1, 2]);
});

test('an error is kept under the field, the item and the part', () => {
  assert.equal(errorKey('links', 2, 'url'), 'links.2.url');
});

test('items read on one line, without what is empty', () => {
  assert.equal(itemsText([{ label: 'Docs', url: '/d' }, { label: 'Blog', url: '' }]), 'label: Docs, url: /d; label: Blog');
  assert.equal(itemsText(null), '');
});

test('messages for the parts of items go when the items are rearranged, the field\'s own stay', () => {
  const errors = { links: 'Too few', 'links.0.url': 'Bad', 'linksmore.0.x': 'Other', name: 'Blank' };
  assert.deepEqual(withoutItemErrors('links', errors), { links: 'Too few', 'linksmore.0.x': 'Other', name: 'Blank' });
  assert.equal(hasItemErrors('links', errors), true);
  assert.equal(hasItemErrors('links', { links: 'Too few' }), false);
});

test('an item is headed by its title field, or else by its number', () => {
  assert.equal(titleOf({ label: ' Docs ' }, 'label', 0), 'Docs');
  assert.equal(titleOf({ label: '' }, 'label', 1), '#2');
  assert.equal(titleOf({ label: 'x' }, undefined, 2), '#3');
});

test('a list or a box starts empty', () => {
  const blank = blankItem([field('tags', { kind: 'tags' }), field('sizes', { kind: 'multi_select' })]);
  assert.deepEqual(blank.data, { tags: [], sizes: [] });
});
