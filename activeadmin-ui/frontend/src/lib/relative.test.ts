import assert from 'node:assert/strict';
import { test } from 'node:test';
import { relativeTime } from './relative.ts';

const now = new Date('2026-12-15T12:00:00Z');
const before = (seconds: number) => new Date(now.getTime() - seconds * 1000);
const read = (seconds: number, locale = 'en') => relativeTime(before(seconds), now, locale);

test('what happened a moment ago is now', () => {
  assert.equal(read(0), 'now');
  assert.equal(read(59), 'now');
});

test('it counts whole units of the biggest one filled', () => {
  assert.equal(read(60), '1 minute ago');
  assert.equal(read(59 * 60 + 59), '59 minutes ago');
  assert.equal(read(3 * 3600), '3 hours ago');
  assert.equal(read(24 * 3600), 'yesterday');
  assert.equal(read(3 * 86400), '3 days ago');
  assert.equal(read(45 * 86400), 'last month');
  assert.equal(read(100 * 86400), '3 months ago');
  assert.equal(read(400 * 86400), 'last year');
});

test('what is still to come reads the other way', () => {
  assert.equal(read(-2 * 3600), 'in 2 hours');
  assert.equal(read(-86400), 'tomorrow');
});

test('it is said in the language asked for', () => {
  assert.match(read(3 * 86400, 'vi'), /3 ngày trước/);
});
