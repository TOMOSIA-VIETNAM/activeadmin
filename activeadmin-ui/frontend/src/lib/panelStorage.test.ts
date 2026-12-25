import assert from 'node:assert/strict';
import test from 'node:test';
import { JSDOM } from 'jsdom';

test('panels on one origin keep separate browser settings and sign-ins', async () => {
  const { window } = new JSDOM('<html data-activeadmin-path="/admin"></html>', {
    url: 'https://panel.test/admin?locale=en',
  });
  Object.assign(globalThis, {
    document: window.document,
    location: window.location,
    localStorage: window.localStorage,
    sessionStorage: window.sessionStorage,
  });
  try {
    const { session } = await import('../api/session.ts');
    const { bindTenant, rememberTenant } = await import('../api/tenant.ts');
    const { chosenLocale } = await import('./i18n.ts');
    const { chooseScheme, setAppearance } = await import('./appearance.ts');
    const { remember, recall } = await import('./stored.ts');
    const browse = await import('../features/list/browse.ts');
    const { panelStorageKey } = await import('./panelPath.ts');
    const root = window.document.documentElement;
    const tenants = [{ key: 'north', label: 'North' }, { key: 'south', label: 'South' }];
    const trail = { query: '', address: '', page: 1, perPage: 10, total: 1, more: false, ids: [1] };

    session.set('admin-session');
    session.setProof('admin-proof');
    rememberTenant('south');
    remember('columns', 'name');
    browse.remember('products', trail);
    chooseScheme('light');
    assert.equal(localStorage.getItem('activeadmin_token'), 'admin-session');
    assert.equal(chosenLocale(), 'en');

    root.dataset.activeadminPath = '/seller';
    assert.equal(session.get(), null);
    assert.equal(session.proof(), null);
    assert.equal(chosenLocale(), null);
    assert.equal(recall('columns'), null);
    assert.equal(browse.recall('products'), undefined);
    assert.equal(bindTenant(tenants).selected?.key, 'north');
    setAppearance({ scheme: 'dark', locked: false });
    assert.equal(root.dataset.theme, 'dark');

    session.set('seller-session');
    session.setProof('seller-proof');
    session.beginImpersonation('seller-impersonation');
    assert.equal(session.get(), 'seller-impersonation');
    session.endImpersonation();
    assert.equal(session.get(), 'seller-session');
    assert.equal(session.proof(), 'seller-proof');
    localStorage.setItem(panelStorageKey('activeadmin_locale'), 'vi');
    remember('columns', 'price');
    browse.remember('products', { ...trail, ids: [2] });
    session.clear();
    browse.forgetTrails();
    assert.equal(session.get(), null);
    assert.equal(browse.recall('products'), undefined);
    assert.equal(chosenLocale(), 'vi');

    root.dataset.activeadminPath = '/admin';
    assert.equal(session.get(), 'admin-session');
    assert.equal(session.proof(), 'admin-proof');
    assert.equal(chosenLocale(), 'en');
    assert.equal(recall('columns'), 'name');
    assert.deepEqual(browse.recall('products'), trail);
    assert.equal(bindTenant(tenants).selected?.key, 'south');

    root.dataset.activeadminPath = '';
    assert.equal(session.get(), null);
    assert.notEqual(panelStorageKey('activeadmin_token'), 'activeadmin_token');
  } finally {
    window.close();
  }
});
