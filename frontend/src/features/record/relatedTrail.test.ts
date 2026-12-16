import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Resource } from '../../api/api.ts';
import { formTrail, readParent, withTrail } from './relatedTrail.ts';

test('carries nested parent links without losing the form parameters', () => {
  const trail = ['departments/1/department_id', 'categories/2/category_id'];
  const [path, query] = withTrail('/admin/products/new?category_id=2&from=categories', trail).split('?');
  assert.equal(path, '/admin/products/new');
  const params = new URLSearchParams(query);
  assert.deepEqual(params.getAll('via'), trail);
  assert.equal(params.get('category_id'), '2');
  assert.equal(params.get('from'), 'categories');
  assert.equal(withTrail('/admin/products/3', []), '/admin/products/3');
});

test('uses the prefilled foreign key when a new form trail is missing or inconsistent', () => {
  const parent = 'categories/2/category_id';
  const other = 'categories/9/category_id';
  const trail = ['departments/1/department_id', parent];
  const query = new URLSearchParams({ category_id: '2', from: 'categories' }).toString();
  const search = (trail: string[]) => withTrail(`/admin/products/new?${query}`, trail).split('?')[1];
  assert.deepEqual(new URLSearchParams(formTrail(search(trail), parent)).getAll('via'), trail);
  assert.deepEqual(new URLSearchParams(formTrail(search([other]), parent)).getAll('via'), [parent]);
  assert.deepEqual(new URLSearchParams(formTrail(query, parent)).getAll('via'), [parent]);
  assert.deepEqual(new URLSearchParams(formTrail(search([other]))).getAll('via'), []);
});

test('looks up only declared has-many paths and refuses malformed references', () => {
  const categories = {
    name: 'categories',
    has_many: [{ resource: 'products', key: 'category_id' }],
  } as Resource;
  assert.deepEqual(readParent('categories/-2/category_id', 'products', [categories]), {
    resource: categories, id: '-2', key: 'category_id',
  });
  assert.equal(readParent('categories/2/category_id', 'users', [categories]), undefined);
  assert.equal(readParent('categories/2/price', 'products', [categories]), undefined);
  assert.equal(readParent('categories/../category_id', 'products', [categories]), undefined);
  assert.equal(readParent('categories/2/category_id/more', 'products', [categories]), undefined);
});
