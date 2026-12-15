import assert from 'node:assert/strict';
import { test } from 'node:test';

import { percent, reached, sliderStep } from './progress.ts';

test('a bar is the share of where it is full', () => {
  assert.equal(percent(25, 100), 25);
  assert.equal(percent(20000, 50000), 40);
  assert.equal(percent(0, 100), 0);
});

test('a value past either end is held to it', () => {
  assert.equal(percent(150, 100), 100);
  assert.equal(percent(-5, 100), 0);
});

test('nothing sensible to show gives an empty bar', () => {
  assert.equal(percent(Number.NaN, 100), 0);
  assert.equal(percent(5, 0), 0);
});

test('the step a value has reached is the last one at or below it', () => {
  const steps = [
    { at: 5000, label: 'Start' },
    { at: 20000, label: 'Seed' },
  ];
  assert.equal(reached(4999, steps), undefined);
  assert.equal(reached(5000, steps)?.label, 'Start');
  assert.equal(reached(30000, steps)?.label, 'Seed');
  assert.equal(reached(10, undefined), undefined);
});

test('a slider moves in hundredths of the bar, and in whole numbers', () => {
  assert.equal(sliderStep(100), 1);
  assert.equal(sliderStep(50), 1);
  assert.equal(sliderStep(50000), 500);
  assert.equal(sliderStep(100, 5), 5);
  assert.equal(sliderStep(50000, 0.5), 0.5);
});
