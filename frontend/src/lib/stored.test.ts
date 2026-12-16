import assert from 'node:assert/strict';
import { test } from 'node:test';
import { recall, recallList, remember, rememberList, toggled, type Place } from './stored.ts';

const memory = (): Place & { all: Map<string, string> } => {
  const all = new Map<string, string>();
  return { all, getItem: (key) => all.get(key) ?? null, setItem: (key, value) => void all.set(key, value) };
};

test('what was kept is there next time', () => {
  const place = memory();
  remember('sidebar', 'narrow', place);
  assert.equal(recall('sidebar', place), 'narrow');
  assert.equal(recall('other', place), null);
});

test('a list is kept as it was', () => {
  const place = memory();
  rememberList('menu', ['a', 'b'], place);
  assert.deepEqual(recallList('menu', place), ['a', 'b']);
});

test('what was kept badly is nothing, not an error', () => {
  const place = memory();
  place.all.set('stationmaster_menu', '{not json');
  assert.deepEqual(recallList('menu', place), []);
  place.all.set('stationmaster_menu', '{"a":1}');
  assert.deepEqual(recallList('menu', place), []);
  place.all.set('stationmaster_menu', '["a", 3, "b"]');
  assert.deepEqual(recallList('menu', place), ['a', 'b']);
});

test('a browser that will not keep anything does no harm', () => {
  const broken: Place = {
    getItem: () => {
      throw new Error('no');
    },
    setItem: () => {
      throw new Error('no');
    },
  };
  remember('a', 'b', broken);
  assert.equal(recall('a', broken), null);
  assert.deepEqual(recallList('a', broken), []);
});

test('a word is added to a list, or taken out if it was there', () => {
  assert.deepEqual(toggled(['a'], 'b'), ['a', 'b']);
  assert.deepEqual(toggled(['a', 'b'], 'a'), ['b']);
});
