import { deepStrictEqual } from 'node:assert';
import { test } from 'node:test';
import type { Field } from '../../api/api.ts';
import { cardColumns } from './layout.ts';

test('cards use their declared order and skip unavailable columns', () => {
  const name = { key: 'name' } as Field;
  const price = { key: 'price', visible_from: 'md' } as Field;
  deepStrictEqual(cardColumns([name, price], ['price', 'category_id', 'name']), [price, name]);
  deepStrictEqual(cardColumns([], ['name']), []);
});
