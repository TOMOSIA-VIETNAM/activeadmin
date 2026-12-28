import assert from 'node:assert/strict';
import { test } from 'node:test';

import { chartColors } from './chartColors.ts';

const palette = ['one', 'two', 'three'];

test('without tones, the palette is taken in turn', () => {
  assert.deepEqual(chartColors(['a', 'b', 'c', 'd'], undefined, palette), ['one', 'two', 'three', 'one']);
});

test('a label with a tone takes its color, and the others keep their place', () => {
  assert.deepEqual(chartColors(['a', 'b', 'c'], { b: 'danger' }, palette), ['one', '#f43f5e', 'three']);
});

test('labels that share a tone take different shades of it', () => {
  assert.deepEqual(chartColors(['paid', 'packed'], { paid: 'info', packed: 'info' }, palette), ['#0ea5e9', '#7dd3fc']);
});

test('a label named like something every object has is not a tone', () => {
  assert.deepEqual(chartColors(['constructor'], {}, palette), ['one']);
});
