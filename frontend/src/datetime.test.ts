import assert from 'node:assert/strict';
import { test } from 'node:test';

// Before any date is made.
process.env.TZ = 'Asia/Ho_Chi_Minh';
const { fromInput, instantOf, toInput } = await import('./datetime.ts');

test('takes a time without a zone as UTC', () => {
  assert.equal(instantOf('2026-01-31T17:00:00').toISOString(), '2026-01-31T17:00:00.000Z');
  assert.equal(instantOf('2026-01-31T17:00:00+00:00').toISOString(), '2026-01-31T17:00:00.000Z');
});

test('keeps a year that is half typed', () => {
  assert.equal(toInput(fromInput('0002-05-06T10:00')).slice(0, 16), '0002-05-06T10:00');
});

test('types in the local zone and stores UTC', () => {
  assert.equal(toInput('2026-01-31T17:00:00Z'), '2026-02-01T00:00');
  assert.equal(toInput('2026-01-31T17:00:05Z'), '2026-02-01T00:00:05');
  assert.equal(fromInput('2026-02-01T00:00'), '2026-01-31T17:00:00.000Z');
  assert.equal(fromInput(''), '');
});
