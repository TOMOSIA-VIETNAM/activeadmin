import assert from 'node:assert/strict';
import { test } from 'node:test';

import { addTags } from './tags.ts';

test('takes several at once, without blanks or repeats', () => {
  assert.deepEqual(addTags(['rust'], ' loco, rust,, web '), ['rust', 'loco', 'web']);
});

test('keeps to what may be chosen', () => {
  assert.deepEqual(addTags([], 'loco, rails', ['loco']), ['loco']);
});
