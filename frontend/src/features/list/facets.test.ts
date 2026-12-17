import assert from 'node:assert/strict';
import { test } from 'node:test';
import { facetSearch, withCounts } from './facets.ts';

const say = (label: string, count: number) => `${label} (${count})`;

test('keeps the narrowing and drops the page', () => {
  const params = new URLSearchParams(
    'page=2&per_page=25&sort=name&q=tea&f.status=draft&scope=live&trashed=1&s.name=Hot&date=2026&cards=1&summaries=1&df.0.field=name&df.0.op=contains&df.0.value=tea',
  );
  assert.equal(
    facetSearch(params),
    'date=2026&df.0.field=name&df.0.op=contains&df.0.value=tea&f.status=draft&q=tea&s.name=Hot&scope=live&trashed=1',
  );
});

test('leaves labels alone until the counts arrive', () => {
  const options = [{ value: 'a', label: 'A', group: 'g' }];
  assert.deepEqual(withCounts(options, undefined, say), options);
});

test('writes a count, and zero when a choice matched nothing', () => {
  const options = [
    { value: 'a', label: 'A' },
    { value: 'b', label: 'B', group: 'g' },
  ];
  const next = withCounts(options, { a: 2 }, say);
  assert.equal(next[0].label, 'A (2)');
  assert.equal(next[1].label, 'B (0)');
  assert.equal(next[1].group, 'g');
  assert.equal(options[0].label, 'A');
});
