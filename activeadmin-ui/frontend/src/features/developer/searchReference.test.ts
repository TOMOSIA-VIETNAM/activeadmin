import assert from 'node:assert/strict';
import { test } from 'node:test';

import { type ReferenceResource, search } from './searchReference.ts';

const field = (key: string, label: string) => ({
  key, label, kind: 'text', columns: [key], targets: [], views: [],
  required: false, readonly: false, sortable: false, searchable: false, filterable: false,
});
const resource = (key: string, label: string, fields: ReturnType<typeof field>[]): ReferenceResource => ({
  key, label, description: null, group: null, cluster: null, table: key, singleton: false, discriminator: null,
  fields, actions: [], filters: [], scopes: [], related: [],
});
const all = [
  resource('orders', 'Đơn hàng', [field('total', 'Tổng tiền'), field('note', 'Ghi chú')]),
  resource('users', 'Người dùng', [field('email', 'Email')]),
];
const found = (query: string) => search(all, query).map((r) => [r.key, r.fields.map((f) => f.key)]);

test('an empty search keeps everything', () => {
  assert.equal(search(all, '  '), all);
});

test('a resource that matches is shown whole, another with only its matching fields', () => {
  assert.deepEqual(found('don hang'), [['orders', ['total', 'note']]]);
  assert.deepEqual(found('TỔNG'), [['orders', ['total']]]);
  assert.deepEqual(found('email'), [['users', ['email']]]);
  assert.deepEqual(found('nothing'), []);
});
