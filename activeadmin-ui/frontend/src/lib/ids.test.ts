import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fromSegment, joinIds, segment, splitIds } from './ids.ts';

test('an id comes back from its segment of the address', () => {
  for (const id of ['007', 'new', 'action', '.', '..', '~', '~new', 'a/b', 'a b', '100%', 'a?b#c', 'thẻ', 'plain']) {
    assert.equal(fromSegment(segment(id)), id);
  }
  assert.equal(segment(12), '12');
  assert.equal(segment('new'), '~new');
  assert.equal(segment('a/b'), 'a%2Fb');
});

test('commas inside ids do not split them', () => {
  const ids = ['a,b', '100%', '%2C', 'plain'];
  assert.deepEqual(splitIds(joinIds(ids)), ids);
});
