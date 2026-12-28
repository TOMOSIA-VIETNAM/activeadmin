import assert from 'node:assert/strict';
import { test } from 'node:test';
import { inGroups } from './groups.ts';

test('puts the choices of a heading together', () => {
  const found = inGroups([{ v: 1 }, { v: 2, group: 'A' }, { v: 3, group: 'A' }, { v: 4, group: 'B' }, { v: 5 }]);
  assert.deepEqual(
    found.map((g) => [g.group, g.options.map((o) => o.v)]),
    [[undefined, [1]], ['A', [2, 3]], ['B', [4]], [undefined, [5]]],
  );
});

test('has no runs for no choices', () => {
  assert.deepEqual(inGroups([]), []);
});
