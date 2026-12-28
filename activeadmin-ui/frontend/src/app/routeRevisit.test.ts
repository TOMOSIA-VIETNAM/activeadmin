import assert from 'node:assert/strict';
import test from 'node:test';
import { JSDOM } from 'jsdom';

test('a saved form can reopen at its current address without a new history entry', async () => {
  const { window } = new JSDOM('', { url: 'https://panel.test/admin/products/new?from=categories' });
  Object.assign(globalThis, {
    window,
    location: window.location,
    history: window.history,
    Event: window.Event,
    dispatchEvent: window.dispatchEvent.bind(window),
  });
  try {
    window.scrollTo = () => {};
    window.confirm = () => false;
    const { go, guard, takeMessage, NAVIGATED } = await import('./route.ts');
    const messages: unknown[] = [];
    window.addEventListener(NAVIGATED, () => messages.push(takeMessage()));
    const address = '/admin/products/new?from=categories';
    const historyLength = window.history.length;

    const unguard = guard(() => true);
    go(address, 'Saved', { revisit: true });
    assert.deepEqual(messages, []);
    unguard();

    go(address, 'Saved');
    assert.deepEqual(messages, []);
    go(address, 'Saved', { revisit: true });
    assert.deepEqual(messages, ['Saved']);
    assert.equal(window.history.length, historyLength);
    assert.equal(window.location.pathname + window.location.search, address);
  } finally {
    window.close();
  }
});
