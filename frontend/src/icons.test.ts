import assert from 'node:assert/strict';
import { test } from 'node:test';
import { iconKind } from './icons.ts';

test('a known name is drawn', () => {
  assert.equal(iconKind('box'), 'name');
  assert.equal(iconKind('credit-card'), 'name');
});

test('an address on this site is a file', () => {
  assert.equal(iconKind('/static/icons/box.svg'), 'file');
});

test('anything else is written as it is', () => {
  for (const icon of ['📦', 'A', 'pakage', 'toString', '//example.com/a.svg', 'https://example.com/a.svg']) {
    assert.equal(iconKind(icon), 'text');
  }
});
