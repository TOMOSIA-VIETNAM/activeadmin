import assert from 'node:assert/strict';
import { test } from 'node:test';

import { filled, pickTranslation, translationsOf } from './translations.ts';

const both = { en: 'Hello', vi: 'Xin chào' };

test('shows the reader their own language', () => {
  assert.equal(pickTranslation(both, ['en', 'vi'], 'vi'), 'Xin chào');
  assert.equal(pickTranslation(both, ['en', 'vi'], 'en'), 'Hello');
});

test('takes a region for its language', () => {
  assert.equal(pickTranslation(both, ['en', 'vi'], 'vi-VN'), 'Xin chào');
});

test('falls back to the default language, then to any', () => {
  assert.equal(pickTranslation({ en: 'Hello' }, ['en', 'vi'], 'vi'), 'Hello');
  assert.equal(pickTranslation({ vi: 'Xin chào' }, ['en', 'vi'], 'fr'), 'Xin chào');
  assert.equal(pickTranslation({ en: '  ', vi: 'Xin chào' }, ['en', 'vi'], 'en'), 'Xin chào');
});

test('is nothing when nothing is there', () => {
  assert.equal(pickTranslation(null, ['en'], 'en'), '');
  assert.equal(pickTranslation({ en: '' }, ['en'], 'en'), '');
  assert.equal(pickTranslation('text', ['en'], 'en'), '');
});

test('keeps only texts', () => {
  assert.deepEqual(translationsOf({ en: 'a', vi: 5, fr: null }), { en: 'a' });
  assert.deepEqual(translationsOf([1]), {});
  assert.equal(filled({ en: ' ' }, 'en'), false);
  assert.equal(filled({ en: 'a' }, 'en'), true);
});
