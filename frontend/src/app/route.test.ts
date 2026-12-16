import assert from 'node:assert/strict';
import test from 'node:test';
import { JSDOM } from 'jsdom';

test('section fragments preserve the current page through browser history', async () => {
  const { window } = new JSDOM('', { url: 'https://panel.test/admin/products/7?from=categories' });
  Object.assign(globalThis, {
    window,
    document: window.document,
    location: window.location,
    history: window.history,
    Event: window.Event,
    dispatchEvent: window.dispatchEvent.bind(window),
  });
  try {
    const { NAVIGATED, watchLinks } = await import('./route.ts');
    watchLinks();
    let navigations = 0;
    window.addEventListener(NAVIGATED, () => navigations++);
    const hashChange = () => new Promise<void>((resolve) => {
      window.addEventListener('hashchange', () => resolve(), { once: true });
    });
    let changed = hashChange();
    window.location.hash = 'sm-panel-0';
    await changed;
    changed = hashChange();
    window.location.hash = 'sm-tab-1';
    await changed;
    changed = hashChange();
    window.history.back();
    await changed;
    assert.equal(window.location.hash, '#sm-panel-0');
    changed = hashChange();
    window.history.forward();
    await changed;
    assert.equal(window.location.hash, '#sm-tab-1');
    assert.equal(window.location.search, '?from=categories');
    assert.equal(navigations, 0);

    window.history.pushState(null, '', '/admin/products/8');
    window.dispatchEvent(new window.Event(NAVIGATED));
    const navigated = new Promise<void>((resolve) => {
      window.addEventListener(NAVIGATED, () => resolve(), { once: true });
    });
    window.history.back();
    await navigated;
    assert.equal(window.location.pathname, '/admin/products/7');
    assert.equal(navigations, 2);
  } finally {
    window.close();
  }
});
