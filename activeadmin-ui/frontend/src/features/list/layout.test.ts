import { deepStrictEqual } from 'node:assert';
import { test } from 'node:test';
import type { Field } from '../../api/api.ts';
import { cardColumns, columnClass, columnData, columnHeadings, groupedColumns } from './layout.ts';

test('cards use their declared order and skip unavailable columns', () => {
  const name = { key: 'name' } as Field;
  const price = { key: 'price', visible_from: 'md' } as Field;
  deepStrictEqual(cardColumns([name, price], ['price', 'category_id', 'name']), [price, name]);
  deepStrictEqual(cardColumns([], ['name']), []);
});

test('column layout preserves the defaults and applies explicit overrides', () => {
  const price = { kind: 'number' } as Field;
  const progress = { ...price, bar: { full: 100 } } as Field;
  const name = { kind: 'text' } as Field;
  deepStrictEqual(columnClass(price), 'text-right');
  deepStrictEqual(columnClass(progress), '');
  deepStrictEqual(columnClass(name), '');
  deepStrictEqual(columnClass({ ...price, align: 'left' }), 'text-left');
  deepStrictEqual(
    columnClass({ ...progress, align: 'center', index_class: 'catalog-price', visible_from: 'md' }),
    'hidden md:table-cell text-center catalog-price',
  );
  deepStrictEqual(columnData({ ...price, index_data: { 'report-key': 'price' } }), { 'data-column-report-key': 'price' });
});

test('headings follow chosen columns and keep responsive header spans aligned', () => {
  const first = { key: 'first', kind: 'heading', on_index: true } as Field;
  const second = { key: 'second', kind: 'heading', on_index: false } as Field;
  const name = { key: 'name', kind: 'text', on_index: true } as Field;
  const price = { key: 'price', kind: 'number', on_index: true, visible_from: 'md' } as Field;
  const status = { key: 'status', kind: 'text', on_index: true } as Field;
  const headings = columnHeadings([first, name, price, second, status]);
  deepStrictEqual(groupedColumns([status, price, name], headings), [
    { heading: undefined, fields: [status] },
    { heading: first, fields: [price, name] },
  ]);
  deepStrictEqual(groupedColumns([price, name], headings, true), [
    { heading: first, fields: [price] },
    { heading: first, fields: [name] },
  ]);
});
