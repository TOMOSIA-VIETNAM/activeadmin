import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  conditionPhrase,
  needsValue,
  operators,
  readConditions,
  sentValue,
  writeConditions,
  type DynamicCondition,
} from './dynamic.ts';

test('offers operators that follow the field', () => {
  assert.deepEqual(operators('text'), ['contains', 'null', 'not_null']);
  assert.deepEqual(operators('number'), ['from', 'to', 'null', 'not_null']);
  assert.deepEqual(operators('select'), ['is', 'null', 'not_null']);
  assert.deepEqual(operators('stamp'), ['null', 'not_null']);
  assert.deepEqual(operators('password'), []);
  assert.equal(needsValue('contains'), true);
  assert.equal(needsValue('null'), false);
});

test('reads conditions in order and stops at a gap', () => {
  const params = new URLSearchParams('df.0.field=name&df.0.op=contains&df.0.value=cable&df.2.field=price&df.2.op=from&df.2.value=10');
  assert.deepEqual(readConditions(params), [{ field: 'name', op: 'contains', value: 'cable' }]);
});

test('writes a condition and leaves an empty operator out of the query', () => {
  const params = new URLSearchParams();
  const conditions: DynamicCondition[] = [
    { field: 'name', op: 'contains', value: 'cable' },
    { field: 'description', op: 'null', value: '' },
  ];
  writeConditions(params, conditions, (condition) => (needsValue(condition.op) ? condition.value : ''));
  assert.equal(
    params.toString(),
    'df.0.field=name&df.0.op=contains&df.0.value=cable&df.1.field=description&df.1.op=null',
  );
});

test('sends a text value as typed and a datetime bound through the day edge', () => {
  const edge = (value: string, end: 'from' | 'to') => `${value}/${end}`;
  assert.equal(sentValue({ field: 'name', op: 'contains', value: '100%' }, 'text', edge), '100%');
  assert.equal(sentValue({ field: 'name', op: 'null', value: 'x' }, 'text', edge), '');
  assert.equal(sentValue({ field: 'created_at', op: 'from', value: '2026-01-31' }, 'datetime', edge), '2026-01-31/from');
});

test('a chip names the operator and the choice', () => {
  const say = (key: string) => key;
  const field = { kind: 'select', options: [{ value: 'draft', label: 'Draft' }] };
  assert.equal(
    conditionPhrase(field, { field: 'status', op: 'is', value: 'draft' }, say),
    'list.op_is Draft',
  );
  assert.equal(
    conditionPhrase(field, { field: 'status', op: 'null', value: '' }, say),
    'list.op_null',
  );
});
