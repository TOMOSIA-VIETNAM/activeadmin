import assert from 'node:assert/strict';
import { test } from 'node:test';
import { windowTitle } from './pageTitle.ts';

test('the tab names the page and then the app', () => {
  assert.equal(windowTitle('Mouse #3', 'Admin'), 'Mouse #3 — Admin');
});

test('a page with no name of its own, or named as the app, is just the app', () => {
  assert.equal(windowTitle(undefined, 'Admin'), 'Admin');
  assert.equal(windowTitle('', 'Admin'), 'Admin');
  assert.equal(windowTitle('Admin', 'Admin'), 'Admin');
});
