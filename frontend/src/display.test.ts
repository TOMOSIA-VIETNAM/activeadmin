import assert from 'node:assert/strict';
import { test } from 'node:test';

process.env.TZ = 'UTC';
const { setDisplay, write } = await import('./display.ts');
const { dayText, edgeOfDay, fromInput, momentText, toInput } = await import('./datetime.ts');

const ZONE = 'Asia/Ho_Chi_Minh';
const none = { timezone: null, date_format: null, date_time_format: null };

test('writes a format with the letters the server knows', () => {
  const at = { year: 2026, month: 2, day: 5, hour: 7, minute: 8, second: 9 };
  assert.equal(write('%d/%m/%Y %H:%M:%S', at), '05/02/2026 07:08:09');
  assert.equal(write('%e.%m.%y 100%%', at), ' 5.02.26 100%');
});

test('types and reads in the zone the app named, not the browser\'s', () => {
  setDisplay({ ...none, timezone: ZONE });
  assert.equal(toInput('2026-01-31T17:00:00Z'), '2026-02-01T00:00');
  assert.equal(fromInput('2026-02-01T00:00'), '2026-01-31T17:00:00.000Z');
  assert.equal(fromInput('2026-02-01T00:00:05'), '2026-01-31T17:00:05.000Z');
  assert.equal(fromInput('not a time'), 'not a time');
  assert.equal(edgeOfDay('2026-02-01', 'to'), '2026-02-01T16:59:59.999Z');
  assert.equal(edgeOfDay('2026-02-01', 'from'), '2026-01-31T17:00:00.000Z');
});

test('follows summer time', () => {
  setDisplay({ ...none, timezone: 'America/New_York' });
  assert.equal(toInput('2026-01-15T12:00:00Z'), '2026-01-15T07:00');
  assert.equal(toInput('2026-07-15T12:00:00Z'), '2026-07-15T08:00');
  assert.equal(fromInput('2026-07-15T08:00'), '2026-07-15T12:00:00.000Z');
  assert.equal(fromInput('2026-01-15T07:00'), '2026-01-15T12:00:00.000Z');
});

test('writes a moment and a day in the app\'s format', () => {
  setDisplay({ timezone: ZONE, date_format: '%d/%m/%Y', date_time_format: '%d/%m/%Y %H:%M' });
  assert.equal(momentText('2026-01-31T17:00:00Z', 'en'), '01/02/2026 00:00');
  assert.equal(dayText('2026-01-31', 'en'), '31/01/2026');
});

test('without a format the browser words it, in the zone if one is named', () => {
  setDisplay({ ...none, timezone: ZONE });
  assert.match(momentText('2026-01-31T17:00:00Z', 'en'), /Feb 1, 2026/);
  setDisplay(none);
  assert.match(momentText('2026-01-31T17:00:00Z', 'en'), /Jan 31, 2026/);
  assert.equal(dayText('nonsense', 'en'), 'nonsense');
});

test('keeps a year that is half typed, also in a named zone', () => {
  setDisplay({ ...none, timezone: ZONE });
  assert.equal(toInput(fromInput('0002-05-06T10:00')).slice(0, 16), '0002-05-06T10:00');
});
