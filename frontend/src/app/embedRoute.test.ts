import assert from 'node:assert/strict';
import test from 'node:test';
import { JSDOM } from 'jsdom';

test('embed pages keep panel links under the embed prefix', async () => {
  const { window } = new JSDOM('<html data-station-path="/admin" data-station-embed="embed"><body></body></html>', {
    url: 'https://panel.test/admin/embed/products?f.status=draft',
  });
  Object.assign(globalThis, {
    window,
    document: window.document,
    location: window.location,
    history: window.history,
    Event: window.Event,
    dispatchEvent: window.dispatchEvent.bind(window),
  });
  window.scrollTo = () => {};
  try {
    const { href, readRoute } = await import('./route.ts');
    const { inEmbed } = await import('../lib/panelPath.ts');
    assert.equal(inEmbed(), true);
    assert.deepEqual(readRoute(), { parts: ['products'], query: 'f.status=draft' });
    assert.equal(href(), '/admin/embed');
    assert.equal(href('products/1'), '/admin/embed/products/1');
    assert.equal(href('api/meta'), '/admin/embed/api/meta');
  } finally {
    window.close();
  }
});
