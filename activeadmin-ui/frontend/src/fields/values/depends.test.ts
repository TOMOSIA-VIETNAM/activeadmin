import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Field } from '../../api/api';
import { clearDependents, withParents } from './depends.ts';

const field = (key: string, depends_on?: string[], kind = 'select') => ({ key, kind, depends_on }) as Field;
const fields = [field('city'), field('district', ['city']), field('ward', ['district'], 'multi_select'), field('name')];

test('clears what depended on a changed field, all the way down', () => {
  const values = { city: 'hue', district: 'd1', ward: ['w1'], name: 'A' };
  assert.deepEqual(clearDependents(fields, values, 'city'), { city: 'hue', district: null, ward: [], name: 'A' });
  assert.deepEqual(clearDependents(fields, values, 'name'), values);
});

test('says what the choices depend on', () => {
  assert.equal(withParents('/o/district?record=2', fields[1], { city: 3 }), '/o/district?record=2&with.city=3');
  assert.equal(withParents('/o/district', fields[1]), '/o/district?with.city=');
  assert.equal(withParents('/o/city', fields[0], { city: 3 }), '/o/city');
});
