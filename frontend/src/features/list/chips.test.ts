import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chipsOf } from './chips.ts';

const words = { yes: 'Yes', no: 'No', from: 'from', to: 'to', locale: 'en' };
const field = (extra: object) => ({ key: 'k', label: 'K', kind: 'text', options: [], filter_many: false, ...extra }) as never;
const status = field({ key: 'status', label: 'Status', kind: 'select', options: [{ value: 'd', label: 'Draft' }, { value: 'p', label: 'Published' }] });
const price = field({ key: 'price', label: 'Price', kind: 'number' });
const cost = field({ key: 'cost', label: 'Cost', kind: 'money', currency: 'USD' });
const active = field({ key: 'active', label: 'Active', kind: 'boolean' });
const category = field({ key: 'category_id', label: 'Category', kind: 'belongs_to' });

test('says nothing for filters that are not set', () => {
  assert.deepEqual(chipsOf([status, price], [], { status: '', 'price.from': '' }, words), []);
});

test('words a choice by its label', () => {
  const [chip] = chipsOf([status], [], { status: 'd' }, words);
  assert.deepEqual([chip.label, chip.text, chip.keys], ['Status', 'Draft', ['status']]);
});

test('puts a range on one chip that takes both ends away', () => {
  const both = chipsOf([price], [], { 'price.from': '10', 'price.to': '50' }, words);
  assert.equal(both.length, 1);
  assert.equal(both[0].text, '10 – 50');
  assert.deepEqual(both[0].keys, ['price.from', 'price.to']);
  assert.equal(chipsOf([price], [], { 'price.to': '50' }, words)[0].text, 'to 50');
  assert.equal(chipsOf([price], [], { 'price.from': '10' }, words)[0].text, 'from 10');
});

test('writes an amount as money', () => {
  assert.equal(chipsOf([cost], [], { 'cost.from': '1250' }, words)[0].text, 'from $12.50');
});

test('words a checkbox, a pick of several, and a custom filter', () => {
  assert.equal(chipsOf([active], [], { active: 'false' }, words)[0].text, 'No');
  const many = field({ key: 'status', label: 'Status', kind: 'select', filter_many: true, options: [{ value: 'd', label: 'Draft' }, { value: 'p', label: 'Published' }] });
  assert.equal(chipsOf([many], [], { status: 'd,p' }, words)[0].text, 'Draft, Published');
  const custom = { key: 'late', label: 'Late', choices: [{ value: '1', label: 'Overdue' }], many: false, default: null, when: null };
  assert.equal(chipsOf([], [custom], { late: '1' }, words)[0].text, 'Overdue');
  assert.equal(chipsOf([], [{ ...custom, choices: null }], { late: 'abc' }, words)[0].text, 'abc');
});

test('leaves a related record to be named by the server', () => {
  const [chip] = chipsOf([category], [], { category_id: '7' }, words);
  assert.equal(chip.text, undefined);
  assert.deepEqual(chip.relation, { field: 'category_id', ids: ['7'] });
  // Several records, one name each.
  const several = field({ key: 'category_id', label: 'Category', kind: 'belongs_to', filter_many: true });
  const [many] = chipsOf([several], [], { category_id: '7,9' }, words);
  assert.deepEqual(many.relation, { field: 'category_id', ids: ['7', '9'] });
});
