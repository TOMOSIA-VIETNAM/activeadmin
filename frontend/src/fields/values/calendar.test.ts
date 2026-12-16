import { deepStrictEqual, equal } from 'node:assert/strict';
import { test } from 'node:test';
import { daysIn, isoDay, monthOf } from './calendar.ts';

test('calendar uses the configured first weekday and includes leap days in UTC', () => {
  const month = monthOf('2024-02-29');
  equal(isoDay(month), '2024-02-01');
  const sunday = daysIn(month, 0);
  const monday = daysIn(month, 1);
  deepStrictEqual(sunday.slice(0, 5).map((day) => day && isoDay(day)), [null, null, null, null, '2024-02-01']);
  deepStrictEqual(monday.slice(0, 4).map((day) => day && isoDay(day)), [null, null, null, '2024-02-01']);
  equal(isoDay(monday.at(-1)!), '2024-02-29');
});
