import assert from 'node:assert/strict';
import { test } from 'node:test';

import { recentRuns } from './recentRuns.ts';

const item = (key: number, record: number, action = 'update', resource = 'products') =>
  ({ key, record, action, resource, title: null, resource_label: resource, label: null, at: '' });
const counted = (items: ReturnType<typeof item>[]) => recentRuns(items).map((run) => [run.item.key, run.times]);

test('the same action on the same record in a row is one run, shown by its newest', () => {
  assert.deepEqual(counted([item(3, 1), item(2, 1), item(1, 1)]), [[3, 3]]);
});

test('another record, action or resource starts a new run', () => {
  assert.deepEqual(counted([item(4, 1), item(3, 2), item(2, 2, 'delete'), item(1, 2, 'delete', 'orders')]), [[4, 1], [3, 1], [2, 1], [1, 1]]);
});

test('actions with something else between them stay apart', () => {
  assert.deepEqual(counted([item(3, 1), item(2, 2), item(1, 1)]), [[3, 1], [2, 1], [1, 1]]);
});
