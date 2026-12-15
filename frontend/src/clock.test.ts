import assert from 'node:assert/strict';
import { test } from 'node:test';

import { inputTime, showTime } from './clock.ts';

test('writes a time the way the language does', () => {
  assert.equal(showTime('18:30:00', 'en-GB'), '18:30');
  assert.equal(showTime('18:30:05.250', 'en-GB'), '18:30:05');
  assert.equal(showTime('soon', 'en-GB'), 'soon');
});

test('gives the input only the seconds worth keeping', () => {
  assert.equal(inputTime('08:00:00'), '08:00');
  assert.equal(inputTime('08:00:30.123456'), '08:00:30');
  assert.equal(inputTime('08:00'), '08:00');
  assert.equal(inputTime(''), '');
});
