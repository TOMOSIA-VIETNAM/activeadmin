import { deepStrictEqual, equal } from 'node:assert/strict';
import { test } from 'node:test';
import type { Field } from '../../api/api.ts';
import { arrayColumns, arrayRows, arrayWords } from './array.ts';

test('collects columns across rows and refuses arrays with non-object entries', () => {
  const field = { kind: 'array' } as Field;
  const rows = arrayRows('[{"name":"first"},{"quantity":2}]');
  deepStrictEqual(arrayColumns(field, rows), [{ key: 'name', label: 'name' }, { key: 'quantity', label: 'quantity' }]);
  deepStrictEqual(arrayRows('["first",{"quantity":2}]'), []);
});

test('history uses declared column order and labels', () => {
  const field = { kind: 'array', array: { rows_per_page: 2, columns: [
    { key: 'quantity', label: 'Quantity' },
    { key: 'name', label: 'Name' },
  ] } } as Field;
  equal(arrayWords(field, [{ name: 'Cable', secret: 'ignore', quantity: 2 }]), 'Quantity=2, Name=Cable');
});
