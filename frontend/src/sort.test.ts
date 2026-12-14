import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clicked, readOrder, writeOrder } from './sort.ts';

const after = (sort: string, key: string, adding = false) => writeOrder(clicked(readOrder(sort), key, adding));

test('a click sorts by that column alone, then turns it round', () => {
  assert.equal(after('', 'price'), 'price');
  assert.equal(after('price', 'price'), '-price');
  assert.equal(after('-price', 'price'), 'price');
  assert.equal(after('name,price', 'price'), 'price');
});

test('Shift+click adds a column, turns it round, then takes it out', () => {
  assert.equal(after('name', 'price', true), 'name,price');
  assert.equal(after('name,price', 'price', true), 'name,-price');
  assert.equal(after('name,-price', 'price', true), 'name');
  assert.equal(after('name,price', 'name', true), '-name,price');
});

test('no more than three columns are sorted by', () => {
  assert.equal(after('a,b,c', 'd', true), 'a,b,c');
  assert.equal(after('a,b,c', 'b', true), 'a,-b,c');
});

test('an old link says the direction apart', () => {
  assert.equal(writeOrder(readOrder('price', 'desc')), '-price');
  assert.equal(writeOrder(readOrder('price', 'asc')), 'price');
  assert.equal(writeOrder(readOrder('name,-price')), 'name,-price');
});
