import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Field } from '../../api/api.ts';
import { arranged, choosable, movedColumn, recallChosen, rememberChosen, setColumnsOwner, shownColumns, toggledColumn } from './chosenColumns.ts';

const field = (key: string, more: Partial<Field> = {}) => ({ key, ...more }) as Field;
const columns = [field('name'), field('price', { toggleable: true }), field('sku', { toggleable: true, hidden_by_default: true })];
const keys = (list: Field[]) => list.map((f) => f.key);
const plain = { reorderable_columns: false };
const free = { reorderable_columns: true };

test('shows what the app shows until the user chooses', () => {
  assert.deepEqual(keys(shownColumns(columns, undefined, plain)), ['name', 'price']);
});

test('a user turns a hidden column on, and a shown one off', () => {
  const on = toggledColumn(columns, undefined, plain, 'sku');
  assert.deepEqual(keys(shownColumns(columns, on, plain)), ['name', 'price', 'sku']);
  const off = toggledColumn(columns, on, plain, 'price');
  assert.deepEqual(keys(shownColumns(columns, off, plain)), ['name', 'sku']);
});

test('only toggleable columns can be hidden', () => {
  const chosen = { hidden: ['name', 'price'], order: [] };
  assert.deepEqual(keys(shownColumns(columns, chosen, plain)), ['name', 'sku']);
});

test('moves a column, and puts new ones after those placed', () => {
  const moved = movedColumn(columns, undefined, free, 'sku', 0);
  assert.deepEqual(keys(arranged(columns, moved, { reorderable: true })), ['sku', 'name', 'price']);
  const later = [...columns, field('notes')];
  assert.deepEqual(keys(arranged(later, moved, { reorderable: true })), ['sku', 'name', 'price', 'notes']);
  assert.deepEqual(keys(arranged(columns, { hidden: [], order: ['gone', 'price'] }, { reorderable: true })), ['price', 'name', 'sku']);
});

test('keeps its own order unless the resource lets users reorder', () => {
  const moved = movedColumn(columns, undefined, free, 'sku', 0);
  assert.deepEqual(keys(shownColumns(columns, moved, plain)), ['name', 'price']);
});

test('has something to choose only if a column can be hidden or moved', () => {
  assert.equal(choosable([field('a')], plain), false);
  assert.equal(choosable([field('a')], free), true);
  assert.equal(choosable(columns, plain), true);
});

test('is kept by user and resource, and what is unreadable is nothing', () => {
  const store: Record<string, string> = {};
  const place = { getItem: (k: string) => store[k] ?? null, setItem: (k: string, v: string) => void (store[k] = v) };
  setColumnsOwner('ann');
  rememberChosen('products', { hidden: ['sku'], order: ['name'] }, place);
  assert.deepEqual(recallChosen('products', place), { hidden: ['sku'], order: ['name'] });
  assert.equal(recallChosen('orders', place), undefined);
  setColumnsOwner('bob');
  assert.equal(recallChosen('products', place), undefined);
  setColumnsOwner('ann');
  rememberChosen('products', undefined, place);
  assert.equal(recallChosen('products', place), undefined);
  store['stationmaster_columns_ann_products'] = '{broken';
  assert.equal(recallChosen('products', place), undefined);
});
