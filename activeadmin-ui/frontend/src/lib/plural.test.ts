import assert from 'node:assert/strict';
import test from 'node:test';
import { pluralMessage } from './plural.ts';

test('selects cardinal plural forms and falls back to other or plain text', () => {
  const messages = {
    items: 'ordinary message',
    'plurals.items.zero': 'zero',
    'plurals.items.one': 'one',
    'plurals.items.two': 'two',
    'plurals.items.few': 'few',
    'plurals.items.many': 'many',
    'plurals.items.other': 'other',
  };
  for (const [count, form] of [[0, 'zero'], [1, 'one'], [2, 'two'], [3, 'few'], [11, 'many'], [100, 'other']] as const) {
    assert.equal(pluralMessage('items', count, 'ar-EG', messages), form);
  }
  assert.equal(pluralMessage('items', 2, 'he-IL', messages), 'two');
  assert.equal(pluralMessage('items', 1, 'vi', messages), 'other');
  assert.equal(pluralMessage('items', 1, 'en', { 'plurals.items.other': 'fallback' }), 'fallback');
  assert.equal(pluralMessage('items', undefined, 'en', messages), 'ordinary message');
  assert.equal(pluralMessage('items', 2, 'ar', { items: 'override' }), 'override');
});
