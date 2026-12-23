import assert from 'node:assert/strict';
import test from 'node:test';
import { JSDOM } from 'jsdom';

const { window } = new JSDOM('<html></html>', { url: 'https://panel.test/admin' });
Object.assign(globalThis, {
  document: window.document,
  localStorage: window.localStorage,
  sessionStorage: window.sessionStorage,
});
const { moveOldNames } = await import('./renamedStorage.ts');

const kept = (place: Storage) => Object.fromEntries(Object.keys(place).sort().map((key) => [key, place.getItem(key)]));

function given(local: Record<string, string>, session: Record<string, string> = {}) {
  localStorage.clear();
  sessionStorage.clear();
  Object.entries(local).forEach(([key, value]) => localStorage.setItem(key, value));
  Object.entries(session).forEach(([key, value]) => sessionStorage.setItem(key, value));
}

test('what was kept under the old names is moved, once', () => {
  given(
    { station_token: 'me', station_mfa: 'proof', station_columns_ann_products: '["name"]', other: 'app' },
    { station_tenant: 'north', 'station.trail.products': '{}' },
  );
  moveOldNames('/admin');
  const moved = {
    activeadmin_columns_ann_products: '["name"]', activeadmin_mfa: 'proof', activeadmin_token: 'me', other: 'app',
  };
  assert.deepEqual(kept(localStorage), moved);
  assert.deepEqual(kept(sessionStorage), { 'activeadmin.trail.products': '{}', activeadmin_tenant: 'north' });

  // Signed out since: nothing is left to sign back in with.
  localStorage.removeItem('activeadmin_token');
  moveOldNames('/admin');
  assert.equal(localStorage.getItem('activeadmin_token'), null);
});

test('a panel moves only what is its own', () => {
  const seller = { 'station_panel:/seller:station_token': 'seller', 'station_panel:/sellers:station_token': 'others' };
  given({ station_token: 'admin', ...seller });
  moveOldNames('/admin');
  assert.deepEqual(kept(localStorage), { activeadmin_token: 'admin', ...seller });
  moveOldNames('/seller');
  assert.deepEqual(kept(localStorage), {
    'activeadmin_panel:/seller:activeadmin_token': 'seller',
    activeadmin_token: 'admin',
    'station_panel:/sellers:station_token': 'others',
  });
});

test('a panel at the root moves its own', () => {
  given({ 'station_panel::station_token': 'root', station_token: 'admin' });
  moveOldNames('');
  assert.deepEqual(kept(localStorage), { 'activeadmin_panel::activeadmin_token': 'root', station_token: 'admin' });
});

test('an old sign-in is never mixed into a new one', () => {
  given({
    activeadmin_token: 'new',
    activeadmin_theme: 'dark',
    station_impersonator_token: 'someone',
    station_mfa: 'their proof',
    station_theme: 'light',
    station_token: 'as someone',
  });
  moveOldNames('/admin');
  assert.deepEqual(kept(localStorage), { activeadmin_theme: 'dark', activeadmin_token: 'new' });
});
