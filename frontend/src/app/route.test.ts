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
    const { LEAVING, NAVIGATED, watchLinks } = await import('./route.ts');
    watchLinks();
    let navigations = 0;
    let departures = 0;
    window.addEventListener(LEAVING, () => departures++);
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
    assert.equal(departures, 0);

    window.history.pushState(null, '', '/admin/products/8');
    window.dispatchEvent(new window.Event(NAVIGATED));
    const navigated = new Promise<void>((resolve) => {
      window.addEventListener(NAVIGATED, () => resolve(), { once: true });
    });
    window.history.back();
    await navigated;
    assert.equal(window.location.pathname, '/admin/products/7');
    assert.equal(navigations, 2);
    assert.equal(departures, 1);
  } finally {
    window.close();
  }
});

test('a nested mount follows panel links and leaves host and asset links to the browser', async () => {
  const { window } = new JSDOM('<html data-activeadmin-path="/staff/office"><body></body></html>', {
    url: 'https://panel.test/staff/office/products/7?from=catalog',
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
    const { LEAVING, href, readRoute, watchLinks } = await import('./route.ts');
    watchLinks();
    assert.deepEqual(readRoute(), { parts: ['products', '7'], query: 'from=catalog' });
    assert.equal(href(), '/staff/office');
    const link = window.document.createElement('a');
    window.document.body.append(link);
    function followedByPanel(path: string) {
      link.href = path;
      let followed = false;
      window.addEventListener('click', (event) => {
        followed = event.defaultPrevented;
        event.preventDefault();
      }, { once: true });
      link.click();
      return followed;
    }

    const departures: string[] = [];
    window.addEventListener(LEAVING, () => departures.push(window.location.pathname));
    assert.equal(followedByPanel(href('products/8')), true);
    assert.equal(window.location.pathname, '/staff/office/products/8');
    assert.equal(followedByPanel('/staff/office-extra'), false);
    assert.equal(followedByPanel(href('api/meta')), false);
    assert.equal(followedByPanel(href('static/theme.js')), false);
    assert.equal(followedByPanel(href('pictures/sample')), false);
    assert.deepEqual(departures, ['/staff/office/products/7']);
  } finally {
    window.close();
  }
});

test('canonical cluster links preserve the mount, queries and fragments while leaving API paths alone', async () => {
  const { window } = new JSDOM('<html data-activeadmin-path="/staff/office"></html>', {
    url: 'https://panel.test/staff/office/products/7/edit?from=catalog#tab',
  });
  Object.assign(globalThis, {
    window,
    document: window.document,
    location: window.location,
    history: window.history,
  });
  const { apiPath, setResourceClusters } = await import('../lib/panelPath.ts');
  try {
    const { canonicalizeResourcePath, href } = await import('./route.ts');
    setResourceClusters([{ key: 'settings', label: 'Settings', resources: ['products'] }]);
    canonicalizeResourcePath();
    const path = '/staff/office/_clusters/settings/products/7/edit?from=catalog#tab';
    assert.equal(window.location.href, 'https://panel.test' + path);
    assert.equal(window.history.length, 1);
    assert.equal(href('products/7/edit?from=catalog#tab'), path);
    assert.equal(href('_clusters/settings'), '/staff/office/_clusters/settings');
    assert.equal(href('categories/7'), '/staff/office/categories/7');
    assert.equal(apiPath('resources/products/7'), '/staff/office/api/resources/products/7');
  } finally {
    setResourceClusters();
    window.close();
  }
});
