import assert from 'node:assert/strict';
import { test } from 'node:test';

import { pill } from './tones.ts';

const options = [
  { value: 'queued', label: 'Queued' },
  { value: 'done', label: 'Done' },
];

test('tells the choices apart when the app gave no colors', () => {
  assert.notEqual(pill({ options }, 'queued'), pill({ options }, 'done'));
});

test('keeps to the colors the app gave, and grays the rest', () => {
  const tones = { done: 'success' as const };
  assert.match(pill({ options, tones }, 'done'), /emerald/);
  assert.match(pill({ options, tones }, 'queued'), /slate/);
});
