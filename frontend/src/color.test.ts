import assert from 'node:assert/strict';
import { test } from 'node:test';
import { hexOf } from './color.ts';

test('every way of writing a hex color comes out the same', () => {
  assert.equal(hexOf('#3B82F6'), '#3b82f6');
  assert.equal(hexOf('3b82f6'), '#3b82f6');
  assert.equal(hexOf(' #38f '), '#3388ff');
});

test('what is not a color is nothing', () => {
  for (const text of ['', '#', '#12', '#1234', '#ggg', 'red', '#12 456']) assert.equal(hexOf(text), undefined, text);
});
