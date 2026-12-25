import assert from 'node:assert/strict';
import { test } from 'node:test';
import { timelineGroups } from './timeline.ts';

test('joins events across pages by the day in the panel zone', () => {
  const rows = [
    { id: 3, at: '2026-06-03T10:00:00Z' },
    { id: 2, at: '2026-06-02T20:00:00Z' },
    { id: 1, at: '2026-06-02T15:00:00' },
  ];
  const byDay = timelineGroups(rows, { field: 'at', kind: 'datetime' }, 'Asia/Ho_Chi_Minh');
  assert.deepEqual([...byDay].map(([day, records]) => [day, records.map(row => row.id)]), [
    ['2026-06-03', [3, 2]],
    ['2026-06-02', [1]],
  ]);
});

test('keeps stored dates and puts hidden or missing dates under the undated heading', () => {
  const rows = [
    { id: 1, day: null },
    { id: 2, day: '2026-06-01' },
    { id: 3, day: '2026-06-01', _hidden: ['day'] },
  ];
  const byDay = timelineGroups(rows, { field: 'day', kind: 'date' }, 'America/Los_Angeles');
  assert.deepEqual([...byDay].map(([day, records]) => [day, records.map(row => row.id)]), [
    ['2026-06-01', [2]],
    ['', [1, 3]],
  ]);
});
