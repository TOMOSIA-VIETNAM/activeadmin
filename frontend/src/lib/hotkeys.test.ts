import assert from 'node:assert/strict';
import test from 'node:test';
import { displayKeys, keyChord } from './hotkeys.ts';

const event = (key: string, flags = {}) => ({
  key, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false,
  isComposing: false, repeat: false, defaultPrevented: false, ...flags,
});

test('matches platform commands and a question mark typed with Shift', () => {
  assert.equal(keyChord(event('Enter', { metaKey: true })), 'Mod+Enter');
  assert.equal(keyChord(event('Enter', { ctrlKey: true })), 'Mod+Enter');
  assert.equal(keyChord(event('?', { shiftKey: true })), '?');
  assert.equal(keyChord(event('N', { shiftKey: true })), 'Shift+n');
  assert.equal(keyChord(event('/')), '/');
  assert.equal(displayKeys('Mod+Enter', true), '⌘+Enter');
  assert.equal(displayKeys('Mod+Enter', false), 'Ctrl+Enter');
});

test('ignores composition, handled events, repeats and unsupported chords', () => {
  for (const flags of [
    { isComposing: true }, { repeat: true }, { defaultPrevented: true },
    { ctrlKey: true, altKey: true }, { ctrlKey: true, shiftKey: true }, { ctrlKey: true, metaKey: true },
  ]) assert.equal(keyChord(event('n', flags)), undefined);
  assert.equal(keyChord(event('Enter')), undefined);
});
