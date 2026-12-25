import assert from 'node:assert/strict';
import { test } from 'node:test';

import { stateClass, stateOf } from './status.ts';

const states = { running: 'loading', done: 'success', error: 'failed', queued: 'neutral' } as const;

test('reads the state the app gave a value', () => {
  assert.equal(stateOf({ states }, 'running'), 'loading');
  assert.equal(stateOf({ states }, 'error'), 'failed');
  assert.equal(stateOf({ states }, 'done'), 'success');
});

test('takes a value it was not told about for none in particular', () => {
  assert.equal(stateOf({ states }, 'lost'), 'neutral');
  assert.equal(stateOf({}, 'running'), 'neutral');
});

test('tells the states apart by color', () => {
  const classes = (['loading', 'success', 'failed', 'neutral'] as const).map(stateClass);
  assert.equal(new Set(classes).size, 4);
  assert.match(stateClass('success'), /emerald/);
  assert.match(stateClass('failed'), /rose/);
});
