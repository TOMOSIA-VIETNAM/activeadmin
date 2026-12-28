import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Field, Resource } from '../../api/api';
import { blankRequired, errorsAfter, firstWithError, hasError, stepsOf, stepToShow } from './steps.ts';

const field = (key: string, section: number, extra: Partial<Field> = {}) =>
  ({ key, section, kind: 'text', ...extra }) as Field;

const step = (label: string, key?: string) => ({ label, key, tab: false, side: false, step: true });

const sections: Resource['sections'] = [
  step('Basics', 'basics'),
  null,
  step('Pricing'),
  step('Stock'),
  { label: 'Seen', tab: false, side: false },
];
const fields = [field('name', 0), field('secret', 1), field('price', 2), field('stock', 3), field('note', 4)];
const steps = stepsOf(sections, fields);

test('steps with nothing for this user or record to fill in are skipped', () => {
  assert.deepEqual(steps.map((s) => s.id), ['sm-step-basics', 'sm-step-2', 'sm-step-3']);
  assert.deepEqual(stepsOf(sections, fields, { 2: { hidden: true } }).map((s) => s.index), [0, 3]);
  assert.deepEqual(stepsOf(sections, [field('price', 2)]).map((s) => s.index), [2]);
  assert.deepEqual(stepsOf(sections, [field('title', 2, { kind: 'heading' })]), []);
});

test('a new record goes no further than it has got; a saved one anywhere', () => {
  assert.equal(stepToShow(steps, '', 0, false)?.index, 0);
  assert.equal(stepToShow(steps, 'sm-step-3', 2, false)?.index, 2);
  assert.equal(stepToShow(steps, 'sm-step-2', 3, false)?.index, 2);
  assert.equal(stepToShow(steps, 'sm-step-3', 0, true)?.index, 3);
  assert.equal(stepToShow(steps, 'sm-step-gone', 3, false)?.index, 0);
  assert.equal(stepToShow([], 'sm-step-3', 3, true), undefined);
});

test('a refusal leads to the first step it is about', () => {
  assert.equal(firstWithError(steps, { stock: 'x', price: 'x' })?.index, 2);
  assert.equal(firstWithError(steps, { 'stock.0.name': 'x' })?.index, 3);
  assert.equal(firstWithError(steps, { '_nested.0.0.name': 'x' })?.index, 3);
  assert.equal(firstWithError(steps, { other: 'x' }), undefined);
  assert.equal(hasError(steps[0].fields, { names: 'x' }), false);
});

test('checking a step leaves what is known about later ones', () => {
  assert.deepEqual(errorsAfter(steps, steps[1], { name: 'a', price: 'b', stock: 'c' }), { stock: 'c' });
});

test('only empty required fields are refused before asking the server', () => {
  const required = (key: string, extra: Partial<Field> = {}) => field(key, 0, { required: true, ...extra });
  const all = [
    required('name'), required('tags'), required('filled'), required('optional', { required: false }),
    required('done', { kind: 'boolean' }), required('password', { kind: 'password' }), required('locked'),
  ];
  const values = { name: '  ', tags: [], filled: 0 };
  assert.deepEqual(blankRequired(all, values, ['locked'], false).map((f) => f.key), ['name', 'tags', 'password']);
  assert.deepEqual(blankRequired(all, values, ['locked'], true).map((f) => f.key), ['name', 'tags']);
});
