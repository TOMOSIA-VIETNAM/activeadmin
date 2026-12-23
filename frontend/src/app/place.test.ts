import assert from 'node:assert/strict';
import { test } from 'node:test';
import { place } from './place.ts';

const meta = { dashboard: false, resources: [{ name: 'posts', in_menu: true }], pages: [{ key: 'stats' }] };
const at = (path: string, known: Parameters<typeof place>[1] = meta) => place(path.split('/'), known);

test('opens the resource the app named, if it can be read', () => {
  const home = { ...meta, dashboard: true, resources: [{ name: 'posts', in_menu: true }, { name: 'orders', in_menu: false }] };
  assert.deepEqual(at('', { ...home, home: 'orders' }), { page: 'list', name: 'orders' });
  assert.deepEqual(at('', { ...home, home: 'secret' }), { page: 'dashboard' });
  assert.deepEqual(at('', { ...home, home: null }), { page: 'dashboard' });
  const ordered = { ...meta, menu: [{ items: [{ resource: 'orders' }] }, { resource: 'posts' }] };
  assert.deepEqual(at('', { ...ordered, resources: [{ name: 'posts', in_menu: true }, { name: 'orders', in_menu: true }] }), { page: 'list', name: 'orders' });
  assert.deepEqual(at('', { ...ordered, resources: [{ name: 'posts', in_menu: true }] }), { page: 'custom', key: 'stats' });
});

test('a resource has a list, new, show and edit', () => {
  assert.deepEqual(at('posts'), { page: 'list', name: 'posts' });
  assert.deepEqual(at('posts/'), { page: 'list', name: 'posts' });
  assert.deepEqual(at('posts/new'), { page: 'new', name: 'posts' });
  assert.deepEqual(at('posts/3'), { page: 'show', name: 'posts', id: '3' });
  assert.deepEqual(at('posts/3/edit'), { page: 'edit', name: 'posts', id: '3' });
});

test('the panel starts on the dashboard, else the first resource or page', () => {
  assert.deepEqual(at('', { ...meta, dashboard: true }), { page: 'dashboard' });
  assert.deepEqual(at(''), { page: 'list', name: 'posts' });
  assert.deepEqual(at('', { ...meta, resources: [] }), { page: 'custom', key: 'stats' });
  assert.deepEqual(at('', { ...meta, resources: [], pages: [] }), { page: 'empty' });
});

test('the root page opens first and its subpage still has a direct address', () => {
  const known = { ...meta, resources: [], pages: [{ key: 'form', parent: 'settings' }, { key: 'settings' }] };
  assert.deepEqual(at('', known), { page: 'custom', key: 'settings' });
  assert.deepEqual(at('_pages/form', known), { page: 'custom', key: 'form' });
});

test('what the menu leaves out has its pages, but the panel does not start there', () => {
  const lines = { name: 'lines', in_menu: false };
  const known = { ...meta, resources: [lines, ...meta.resources] };
  assert.deepEqual(at('', known), { page: 'list', name: 'posts' });
  assert.deepEqual(at('lines/3', known), { page: 'show', name: 'lines', id: '3' });
  assert.deepEqual(at('', { ...meta, resources: [lines] }), { page: 'custom', key: 'stats' });
});

test('a named dashboard has its own address', () => {
  const known = { ...meta, resources: [], pages: [], dashboards: [{ key: 'sales' }] };
  assert.deepEqual(at('', known), { page: 'board', key: 'sales' });
  assert.deepEqual(at('_dashboards/sales', { ...meta, dashboards: [{ key: 'sales' }] }), { page: 'board', key: 'sales' });
  assert.deepEqual(at('_dashboards/missing', { ...meta, dashboards: [{ key: 'sales' }] }), { page: 'not_found' });
  assert.deepEqual(at('_dashboards/sales/extra', { ...meta, dashboards: [{ key: 'sales' }] }), { page: 'not_found' });
});

test('any other address is not found', () => {
  assert.deepEqual(at('_pages/stats'), { page: 'custom', key: 'stats' });
  for (const path of ['nothing', 'nothing/3', '_pages', '_pages/nothing', '_pages/stats/x', 'posts/3/x', 'posts/new/edit', 'posts/3/edit/x']) {
    assert.deepEqual(at(path), { page: 'not_found' }, path);
  }
});

test('configuration status is only available while authorized', () => {
  assert.deepEqual(at('status'), { page: 'not_found' });
  assert.deepEqual(at('status', { ...meta, status_page: true }), { page: 'status' });
  assert.deepEqual(at('status/extra', { ...meta, status_page: true }), { page: 'not_found' });
  assert.deepEqual(at('status', { ...meta, resources: [{ name: 'status', in_menu: true }] }), { page: 'list', name: 'status' });
});

test('a singleton opens on its one record, where a list would be', () => {
  const known = { ...meta, resources: [{ name: 'settings', in_menu: true, singleton: true }, { name: 'posts', in_menu: true }] };
  assert.deepEqual(at('settings', known), { page: 'single', name: 'settings' });
  assert.deepEqual(at('posts', known), { page: 'list', name: 'posts' });
  assert.deepEqual(at('', { ...known, home: 'settings' }), { page: 'single', name: 'settings' });
  assert.deepEqual(at('settings/3', known), { page: 'show', name: 'settings', id: '3' });
});

test('the webhook deliveries are only for those allowed to see them', () => {
  assert.deepEqual(at('_webhooks', { ...meta, webhook_log: true }), { page: 'webhooks' });
  assert.deepEqual(at('_webhooks'), { page: 'not_found' });
});
