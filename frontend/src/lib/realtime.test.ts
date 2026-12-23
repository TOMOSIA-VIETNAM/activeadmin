import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ageOf, uncovered, hiddenDelay, readEvents, retryDelay, watchList } from './realtime.ts';

test('reads whole events and keeps the rest for later', () => {
  const first = readEvents(': ping\n\nevent: change\ndata: {"a":1}\n\nevent: rea');
  assert.deepEqual(first.events, [{ name: 'change', data: '{"a":1}' }]);
  assert.deepEqual(readEvents(`${first.rest}dy\r\ndata: {}\r\n\r\n`).events, [{ name: 'ready', data: '{}' }]);
});

test('watches each resource once', () => {
  assert.deepEqual(
    watchList([
      { resource: 'b', ids: ['2'] },
      { resource: 'a', ids: [] },
      { resource: 'b', ids: ['1', '2'] },
    ]),
    [{ resource: 'a', ids: [] }, { resource: 'b', ids: ['1', '2'] }],
  );
});

test('waits longer after each failure, to a point', () => {
  assert.equal(retryDelay(0, 1), 1000);
  assert.equal(retryDelay(3, 1), 8000);
  assert.equal(retryDelay(30, 1), 30_000);
  assert.equal(retryDelay(0, 0), 500);
});

test('lets go of a hidden tab sooner over HTTP/1.1', () => {
  assert.ok(hiddenDelay('http/1.1') < hiddenDelay('h2'));
});

test('asks to hear from the earliest moment not covered', () => {
  assert.equal(ageOf(10_000, [9_000, 4_000]), 6_500);
  assert.equal(ageOf(10_000, []), undefined);
});

test('catches up only on what a lost stream listened for', () => {
  const [old, fresh] = [{ asOf: 1 }, { asOf: 9 }];
  assert.deepEqual(uncovered([old], new Set([old]), 5), [5]);
  assert.deepEqual(uncovered([old, fresh], new Set([old]), 5), [9, 5]);
  assert.deepEqual(uncovered([fresh], new Set([old]), 5), [9]);
});
