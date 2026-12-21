import { apiPath } from '../lib/panelPath.ts';
const KEY = 'stationmaster_tenant';

export type TenantChoice = { key: string; label: string };

let active: string | undefined;

export function bindTenant(tenants: TenantChoice[]) {
  const preferred = sessionStorage.getItem(KEY);
  const selected = tenants.find(({ key }) => key === preferred) ?? tenants[0];
  active = selected?.key;
  if (active) rememberTenant(active);
  return { selected, replaced: preferred !== null && preferred !== selected?.key };
}

export function rememberTenant(key: string) {
  sessionStorage.setItem(KEY, key);
}

export function clearTenant() {
  sessionStorage.removeItem(KEY);
  active = undefined;
}

export function tenantApi(url: string) {
  const base = apiPath('');
  if (!active || !url.startsWith(base)) return url;
  const path = url.slice(base.length);
  const root = path.split(/[/?]/, 1)[0];
  if (root === 'locale' || root === 'mfa' || root === 'tenants') return url;
  return `${base}tenants/${encodeURIComponent(active)}/${path}`;
}
