import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Field } from '../../api/api.ts';
import { blankItem, copyItem, dropIndex, titleOf, errorKey, fromItems, hasItemErrors, itemsText, move, partUrl, toItems, valuesUnder, withoutDirectUploads, withoutItemErrors } from './repeater.ts';

const field = (key: string, extra: Partial<Field> = {}) => ({ key, kind: 'text', ...extra }) as Field;

test('items come from the objects in a value, in order', () => {
  const list = field('links', { kind: 'repeater' });
  const items = toItems(list, [{ a: 1 }, 'x', null, { a: 2 }]);
  assert.deepEqual(fromItems(items), [{ a: 1 }, { a: 2 }]);
  assert.deepEqual(toItems(list, null), []);
  assert.deepEqual(toItems(list, { a: 1 }), []);
});

test('items keep an identity of their own while they move', () => {
  const [a, b] = toItems(field('links', { kind: 'repeater' }), [{ n: 'a' }, { n: 'b' }]);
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
  const parts = [field('label'), field('url'), field('tags', { kind: 'repeater', items: [field('name')] })];
  const list = field('links', { kind: 'repeater', items: parts });
  const show = (part: Field, value: unknown): string => (part.kind === 'repeater' ? itemsText(part, value, (_, v) => String(v)) : String(value));
  const items = [{ label: 'Docs', url: '/d', tags: [{ name: 'a' }, { name: 'b' }] }, { label: 'Blog', url: '', tags: [] }];
  assert.equal(itemsText(list, items, show), 'label: Docs, url: /d, tags: [name: a; name: b]; label: Blog');
  assert.equal(itemsText(list, null, show), '');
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
  const list = field('links', { kind: 'repeater', items: [field('tags', { kind: 'repeater', items: [field('by')] })] });
  assert.deepEqual(valuesUnder(list, items, ['tags', 'by']), [1, 2, 3]);
  assert.deepEqual(valuesUnder(list, null, ['tags']), []);
});

test('a copy leaves direct uploads behind', () => {
  const fields = [field('photo', { kind: 'file', direct_upload: true }), field('doc', { kind: 'file' }), field('more', { kind: 'repeater', items: [field('shots', { kind: 'files', direct_upload: true })] })];
  assert.deepEqual(withoutDirectUploads(field('x', { kind: 'repeater', items: fields }), [{ photo: 'a', doc: 'b', more: [{ shots: ['c'] }] }]), [{ photo: '', doc: 'b', more: [{ shots: [] }] }]);
});

test('a dragged item lands after those whose middle is above the pointer', () => {
  const boxes = [{ top: 0, bottom: 10 }, { top: 10, bottom: 20 }, { top: 20, bottom: 30 }];
  assert.equal(dropIndex(2, boxes, 2), 0);
  assert.equal(dropIndex(17, boxes, 0), 1);
  assert.equal(dropIndex(29, boxes, 0), 2);
  assert.equal(dropIndex(5, boxes, 0), 0);
});

const blocks = field('content', {
  kind: 'blocks',
  items: [
    field('heading', { kind: 'block', label: 'Heading', items: [field('text')] }),
    field('image', { kind: 'block', label: 'Image', items: [field('src', { kind: 'file', direct_upload: true }), field('by')] }),
  ],
});
const gone = { type: 'video', unavailable: true, ref: 'abc' };
const held = [{ type: 'heading', data: { text: 'Hi' } }, gone, { type: 'image', data: { src: 'a.png', by: 7 } }];

test('blocks are sent back as type and data, one whose type is gone as it came', () => {
  const items = toItems(blocks, held);
  assert.deepEqual(items.map((i) => i.type), ['heading', 'video', 'image']);
  assert.deepEqual(fromItems(items), held);
  assert.deepEqual(fromItems([blankItem([field('text')], 'heading')]), [{ type: 'heading', data: { text: '' } }]);
});

test('a copied block has an identity and data of its own, without direct uploads', () => {
  const image = toItems(blocks, held)[2];
  const copy = copyItem(blocks, image);
  assert.notEqual(copy.id, image.id);
  assert.notEqual(copy.data, image.data);
  assert.deepEqual(fromItems([copy]), [{ type: 'image', data: { src: '', by: 7 } }]);
});

test('a copy of the record leaves out blocks whose type is gone', () => {
  assert.deepEqual(withoutDirectUploads(blocks, held), [{ type: 'heading', data: { text: 'Hi' } }, { type: 'image', data: { src: '', by: 7 } }]);
});

test('values inside blocks are found by type and key', () => {
  assert.deepEqual(valuesUnder(blocks, held, ['image', 'by']), [7]);
  assert.deepEqual(valuesUnder(blocks, held, ['video', 'by']), []);
});

test('blocks on one line are headed by their type', () => {
  const show = (_: Field, value: unknown) => String(value);
  assert.equal(itemsText(blocks, held, show, (type) => `${type}?`), 'Heading (text: Hi); video?; Image (src: a.png, by: 7)');
});
