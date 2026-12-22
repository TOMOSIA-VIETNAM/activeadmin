import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Field } from '../../api/api.ts';
import { blankItem, dropIndex, titleOf, errorKey, fromItems, hasItemErrors, itemsText, move, partUrl, toItems, valuesUnder, withoutDirectUploads, withoutItemErrors } from './repeater.ts';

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
  const parts = [field('label'), field('url'), field('tags', { kind: 'repeater' })];
  const show = (part: Field, value: unknown) => (part.kind === 'repeater' ? itemsText(value, [field('name')], (_, v) => String(v)) : String(value));
  const items = [{ label: 'Docs', url: '/d', tags: [{ name: 'a' }, { name: 'b' }] }, { label: 'Blog', url: '', tags: [] }];
  assert.equal(itemsText(items, parts, show), 'label: Docs, url: /d, tags: [name: a; name: b]; label: Blog');
  assert.equal(itemsText(null, parts, show), '');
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

test('a list inside an item starts empty', () => {
  assert.deepEqual(blankItem([field('shots', { kind: 'files' }), field('tags', { kind: 'repeater' })]).data, { shots: [], tags: [] });
});

test('an error of a list inside an item marks every list around it', () => {
  const errors = { 'links.2.tags.0.url': 'Bad' };
  assert.equal(hasItemErrors('links.2', errors), true);
  assert.equal(hasItemErrors('links.2.tags', errors), true);
  assert.equal(hasItemErrors('links.1', errors), false);
  assert.deepEqual(withoutItemErrors('links.2.tags', { ...errors, 'links.2.url': 'Kept' }), { 'links.2.url': 'Kept' });
});

test('a field of an item has its own address, before the query', () => {
  assert.equal(partUrl('/r/uploads/links', 'photo'), '/r/uploads/links.photo');
  assert.equal(partUrl('/r/options/links?record=1', 'owner'), '/r/options/links.owner?record=1');
});

test('values are found through the items of each list', () => {
  const items = [{ tags: [{ by: 1 }, { by: 2 }] }, { tags: [] }, { tags: [{ by: 3 }] }];
  assert.deepEqual(valuesUnder(items, ['tags', 'by']), [1, 2, 3]);
  assert.deepEqual(valuesUnder(null, ['tags']), []);
});

test('a copy leaves direct uploads behind', () => {
  const fields = [field('photo', { kind: 'file', direct_upload: true }), field('doc', { kind: 'file' }), field('more', { kind: 'repeater', items: [field('shots', { kind: 'files', direct_upload: true })] })];
  assert.deepEqual(withoutDirectUploads(fields, [{ photo: 'a', doc: 'b', more: [{ shots: ['c'] }] }]), [{ photo: '', doc: 'b', more: [{ shots: [] }] }]);
});

test('a dragged item lands after those whose middle is above the pointer', () => {
  const boxes = [{ top: 0, bottom: 10 }, { top: 10, bottom: 20 }, { top: 20, bottom: 30 }];
  assert.equal(dropIndex(2, boxes, 2), 0);
  assert.equal(dropIndex(17, boxes, 0), 1);
  assert.equal(dropIndex(29, boxes, 0), 2);
  assert.equal(dropIndex(5, boxes, 0), 0);
});
