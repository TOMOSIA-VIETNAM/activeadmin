import assert from 'node:assert/strict';
import test from 'node:test';
import { bindTenant, clearTenant, rememberTenant, tenantApi } from './tenant.ts';

test('pins the current document to its verified tenant until navigation', () => {
  const storage = new Map<string, string>();
  Object.defineProperty(globalThis, 'sessionStorage', {
    configurable: true,
    value: {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => storage.set(key, value),
      removeItem: (key: string) => storage.delete(key),
    },
  });

  const north = { key: 'north', label: 'North' };
  const south = { key: 'south', label: 'South' };
  assert.deepEqual(bindTenant([north, south]), { selected: north, replaced: false });
  rememberTenant('south');
  assert.equal(tenantApi('/admin/api/resources/products/1'), '/admin/api/tenants/north/resources/products/1');
  assert.deepEqual(bindTenant([north, south]), { selected: south, replaced: false });
  assert.equal(tenantApi('/admin/api/dashboard?range=week'), '/admin/api/tenants/south/dashboard?range=week');
  assert.equal(tenantApi('/admin/api/mfa/verify'), '/admin/api/mfa/verify');
  assert.equal(tenantApi('/admin/api/tenants'), '/admin/api/tenants');
  assert.equal(tenantApi('/admin/api/locale'), '/admin/api/locale');
  assert.deepEqual(bindTenant([north]), { selected: north, replaced: true });
  Object.defineProperty(globalThis, 'document', {
    value: { documentElement: { dataset: { stationmasterPath: '/staff/office' } } },
    configurable: true,
  });
  try {
    assert.equal(tenantApi('/staff/office/api/dashboard'), '/staff/office/api/tenants/north/dashboard');
    assert.equal(tenantApi('/staff/office/api/locale'), '/staff/office/api/locale');
    assert.equal(tenantApi('/api/auth/login'), '/api/auth/login');
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
  }
  clearTenant();
  assert.equal(tenantApi('/admin/api/meta'), '/admin/api/meta');
});
