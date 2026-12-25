import assert from 'node:assert/strict';
import test from 'node:test';
import { savedSidebarWidth, sidebarLimit } from './sidebarWidth.ts';

const sidebar = { width: 224, min_width: 160, max_width: 480, resizable: true };

test('accepts stored integer widths only within the available range', () => {
  for (const value of [null, '', 'too-wide', '159', '320px', '320.5', '481']) {
    assert.equal(savedSidebarWidth(value, sidebar), 224, value ?? 'missing');
  }
  assert.equal(savedSidebarWidth('160', sidebar), 160);
  assert.equal(savedSidebarWidth('480', sidebar), 480);
  assert.equal(savedSidebarWidth('360', { ...sidebar, resizable: false }), 224);
});

test('keeps the stored width distinct from the limit for a smaller viewport', () => {
  const stored = savedSidebarWidth('460', sidebar);
  assert.equal(Math.min(stored, sidebarLimit(800, sidebar)), 320);
  assert.equal(Math.min(stored, sidebarLimit(1400, sidebar)), 460);
  assert.equal(sidebarLimit(1600, sidebar), 480);
});
