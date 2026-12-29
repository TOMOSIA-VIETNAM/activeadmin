import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Field } from '../../api/api.ts';
import { keptQuery, usableQuery } from './savedViews.ts';

const field = (key: string, more: Partial<Field> = {}) => ({ key, ...more }) as Field;
const resource = {
  fields: [
    field('name', { sortable: true, searchable_individually: true }),
    field('price', { sortable: true, filterable: true }),
    field('secret', {}),
  ],
  scopes: [{ key: 'published', label: 'Published' }],
  trash: false,
  page_sizes: [10, 25],
};

test('keeps the address but not the page', () => {
  assert.equal(keptQuery('?q=a&page=3&cursor=x&sort=-price'), 'q=a&sort=-price');
  assert.equal(keptQuery(''), '');
});

test('leaves out what this user has no field for', () => {
  const query = 'q=mouse&sort=-price,secret&f.price.from=3&f.secret=1&s.name=x&s.secret=y';
  assert.equal(usableQuery(query, resource), 'q=mouse&sort=-price&f.price.from=3&s.name=x');
});

test('leaves out a tab, page size or trash they do not have', () => {
  assert.equal(usableQuery('scope=published&per_page=25', resource), 'scope=published&per_page=25');
  assert.equal(usableQuery('scope=gone&per_page=99&trashed=1', resource), '');
});

test('leaves out anything it does not know', () => {
  assert.equal(usableQuery('cards=1&x=1&page=4', resource), '');
});

test('keeps a dynamic condition on a filterable field', () => {
  const open = { ...resource, dynamic_filters: true };
  const query = 'df.0.field=price&df.0.op=from&df.0.value=3&df.1.field=secret&df.1.op=contains&df.1.value=x&df.2.field=price&df.2.op=nope&df.2.value=1';
  assert.equal(usableQuery(query, open), 'df.0.field=price&df.0.op=from&df.0.value=3');
  assert.equal(usableQuery(query, resource), '');
});

test('keeps a date only where the list has a date bar', () => {
  const dated = { ...resource, date_hierarchy: 'created_at' };
  assert.equal(usableQuery('date=2026-03', dated), 'date=2026-03');
  assert.equal(usableQuery('date=2026-03-15&q=a', dated), 'date=2026-03-15&q=a');
  assert.equal(usableQuery('date=last-week', dated), '');
  assert.equal(usableQuery('date=2026-03', resource), '');
});

test('keeps the app\u2019s own filters, the layout and the grouping', () => {
  const offering = { ...resource, filters: [{ key: 'on_sale' }], group_by: ['price'], kanban: { field: 'name', movable: true } } as never;
  const saved = 'f.on_sale=true&view=kanban&group=price';
  assert.equal(usableQuery(saved, offering), saved);
  assert.equal(usableQuery(saved, resource), '');
});
