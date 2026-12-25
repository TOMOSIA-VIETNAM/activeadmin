import assert from 'node:assert/strict';
import { test } from 'node:test';
import { groupedOrder, groupLabel, groupRuns } from './grouping.ts';

test('sorts by the group first, then by what was chosen', () => {
  const order = [{ key: 'price', descending: true }, { key: 'status', descending: true }];
  assert.deepEqual(groupedOrder('status', order), [
    { key: 'status', descending: false },
    { key: 'price', descending: true },
  ]);
});

test('sorts by at most three columns', () => {
  const order = ['a', 'b', 'c'].map((key) => ({ key, descending: false }));
  assert.equal(groupedOrder('g', order).length, 3);
});

test('words a group by the record name, the app wording or the value', () => {
  assert.equal(groupLabel('category_id', { _labels: { category_id: 'Books' }, category_id: 3 }), 'Books');
  assert.equal(groupLabel('status', { _formatted: { status: 'Live' }, status: 'live' }), 'Live');
  assert.equal(groupLabel('status', { status: 'draft' }), 'draft');
  assert.equal(groupLabel('status', { status: null }), '');
});

test('cuts the rows where the group changes', () => {
  const rows = [{ s: 'a' }, { s: 'a' }, { s: 'b' }, { s: null }];
  const runs = groupRuns('s', rows);
  assert.deepEqual(runs.map((r) => [r.label, r.rows.length]), [['a', 2], ['b', 1], ['', 1]]);
});

test('keeps same-named relations and formatted values in distinct groups', () => {
  const rows = [
    { category: 1, _labels: { category: 'Office' } },
    { category: 1, _labels: { category: 'Office' } },
    { category: 2, _labels: { category: 'Office' } },
  ];
  const groups = groupRuns('category', rows);
  assert.deepEqual(groups.map(({ key, label, rows }) => [key, label, rows.length]), [
    ['1', 'Office', 2], ['2', 'Office', 1],
  ]);
  const status = groupRuns('status', [{ status: 'ready' }, { status: 'done' }], [
    { value: 'ready', label: 'Ready' }, { value: 'done', label: 'Done' },
  ]);
  assert.deepEqual(status.map(({ label }) => label), ['Ready', 'Done']);
});
