import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { MetricDisplay } from '../../api/api.ts';
import { formatMetric, formatMetricChange } from './metric.ts';

const decimal: MetricDisplay = { prefix: '$', suffix: ' USD', format: { style: 'decimal', digits: 2 }, trend: null };

test('formats metrics before adding affixes and preserves the current locale', () => {
  assert.equal(formatMetric(1250.5, 'en', decimal), '$1,250.50 USD');
  assert.equal(formatMetric(1250.5, 'vi', decimal), '$1.250,50 USD');
  assert.equal(formatMetric(2000, 'en', { ...decimal, format: { style: 'compact' } }), '$2K USD');
  assert.equal(formatMetric(null, 'en', decimal), '—');
  assert.equal(formatMetric('OK', 'vi', { ...decimal, format: null }), '$OK USD');
  assert.equal(formatMetric(1250.5, 'en'), '1,250.5');
});

test('formats the sign, percent and fraction in both panel languages', () => {
  assert.equal(formatMetricChange(0.125, 'en'), '+12.5%');
  assert.equal(formatMetricChange(-0.125, 'vi'), '-12,5%');
  assert.equal(formatMetricChange(0, 'vi'), '0%');
});
