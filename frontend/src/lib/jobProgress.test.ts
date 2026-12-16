import assert from 'node:assert/strict';
import { test } from 'node:test';

const { fraction } = await import('./jobProgress.ts');

test('a job is as far along as the records its batches went through, good or bad', () => {
  assert.equal(fraction({ total: 10, done: 4, failed: 1 }), 0.5);
  assert.equal(fraction({ total: 10, done: 10, failed: 0 }), 1);
  assert.equal(fraction({ total: 2, done: 2, failed: 2 }), 1);
});

test('a job with no records has no fraction', () => {
  assert.equal(fraction({ total: 0, done: 0, failed: 0 }), null);
});
