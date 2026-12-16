import { deepStrictEqual, equal } from 'node:assert/strict';
import { test } from 'node:test';
import { coordinateParts, mapFrame, pointOf } from './location.ts';

test('retains coordinate order and accepts zero without treating it as empty', () => {
  deepStrictEqual(coordinateParts(' 0, -122.5 '), ['0', '-122.5']);
  deepStrictEqual(pointOf('0, -122.5'), [0, -122.5]);
  equal(pointOf(', 10'), undefined);
  equal(pointOf('91, 10'), undefined);
  equal(pointOf('1, 181'), undefined);
  equal(pointOf('1, 2, 3'), undefined);
});

test('constrains an embed to the map bounds with a latitude-longitude marker', () => {
  const url = new URL(mapFrame([90, -180]));
  equal(url.origin, 'https://www.openstreetmap.org');
  equal(url.searchParams.get('bbox'), '-180,89.99,-179.985,90');
  equal(url.searchParams.get('marker'), '90,-180');
});
