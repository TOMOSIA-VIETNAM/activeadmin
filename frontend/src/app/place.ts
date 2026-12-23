// Which page of the panel an address asks for.
import type { Meta, Resource } from '../api/api';
import { clusterPath } from '../lib/panelPath.ts';
import { fromSegment } from '../lib/ids.ts';

export type RecordParent = { name: string; id: string; key: string };

export type Place =
  | { page: 'dashboard' }
  | { page: 'board'; key: string }
  | { page: 'custom'; key: string }
  | { page: 'roles' }
  | { page: 'status' }
  | { page: 'history' }
  | { page: 'webhooks' }
  | { page: 'reference' | 'columns' }
  | { page: 'list' | 'new' | 'single'; name: string }
  | { page: 'show' | 'edit'; name: string; id: string; parent?: RecordParent }
  | { page: 'action'; name: string; key: string }
  /** The panel has nothing to show at all. */
  | { page: 'empty' }
  /** No such page, or one this user doesn't get to hear of. */
  | { page: 'not_found' };

type MenuHome = { resource?: string; items?: MenuHome[] };
type KnownResource = Pick<Resource, 'name' | 'in_menu' | 'singleton' | 'nested_in'> & { has_many?: Pick<Resource['has_many'][number], 'resource' | 'key'>[] };
type Known = Pick<Meta, 'dashboard' | 'clusters'> & { roles?: boolean; status_page?: boolean; audit_log?: boolean; webhook_log?: boolean; developer_tools?: boolean } & { home?: string | null; menu?: MenuHome[] } & { resources: KnownResource[]; pages: { key: string; parent?: string }[]; dashboards?: { key: string }[] };

function menuHome(menu: MenuHome[]): string | undefined {
  for (const entry of menu) {
    if (entry.resource) return entry.resource;
    if (entry.items) {
      const found = menuHome(entry.items);
      if (found) return found;
    }
  }
}

const NOT_FOUND: Place = { page: 'not_found' };

/** `parts` are those of the address after `/admin`. */
export function place(parts: string[], meta: Known): Place {
  // What a resource opens on: its list, or its one record.
  const home = (name: string): Place => ({ page: meta.resources.find((r) => r.name === name)?.singleton ? 'single' : 'list', name });
  const [name, second, third, ...more] = parts.filter(Boolean);
  if (name === undefined) {
    // The one the app named, if this user may read it.
    if (meta.home && meta.resources.some((r) => r.name === meta.home)) return home(meta.home);
    if (meta.dashboard) return { page: 'dashboard' };
    if (meta.menu) {
      const named = menuHome(meta.menu);
      if (named && meta.resources.some((resource) => resource.name === named)) return home(named);
    } else {
      const first = meta.resources.find((r) => r.in_menu);
      if (first) return home(first.name);
    }
    const member = meta.clusters?.[0]?.resources[0];
    if (member) return home(member);
    if (meta.dashboards?.length) return { page: 'board', key: meta.dashboards[0].key };
    const root = meta.pages.find((page) => !page.parent);
    return root ? { page: 'custom', key: root.key } : { page: 'empty' };
  }
  if (name === '_clusters') {
    const cluster = meta.clusters?.find((entry) => clusterPath(entry.key) === `_clusters/${second}`);
    const member = third ?? cluster?.resources[0];
    if (!member || !cluster?.resources.includes(member)) return NOT_FOUND;
    return place(third === undefined ? [member] : [member, ...more], meta);
  }
  if (name === 'status' && meta.status_page && second === undefined) return { page: 'status' };
  if (name === '_roles') return meta.roles && second === undefined ? { page: 'roles' } : NOT_FOUND;
  if (name === '_history') return meta.audit_log && second === undefined ? { page: 'history' } : NOT_FOUND;
  if (name === '_webhooks') return meta.webhook_log && second === undefined ? { page: 'webhooks' } : NOT_FOUND;
  if (name === '_developer') {
    if (!meta.developer_tools || third !== undefined) return NOT_FOUND;
    if (second === undefined) return { page: 'reference' };
    return second === 'columns' ? { page: 'columns' } : NOT_FOUND;
  }
  if (name === '_pages') {
    const known = third === undefined && meta.pages.some((p) => p.key === second);
    return known ? { page: 'custom', key: second } : NOT_FOUND;
  }
  if (name === '_dashboards') {
    const known = third === undefined && meta.dashboards?.some((board) => board.key === second);
    return known ? { page: 'board', key: second } : NOT_FOUND;
  }
  const resource = meta.resources.find((r) => r.name === name);
  if (!resource) return NOT_FOUND;
  if (more.length) {
    const [id, suffix, ...extra] = more;
    const child = meta.resources.find((r) => r.name === third);
    const nested = child?.nested_in;
    if (extra.length || (suffix !== undefined && suffix !== 'edit') || !second || !third ||
        nested?.resource !== name || !resource.has_many?.some((r) => r.resource === third && r.key === nested.key)) return NOT_FOUND;
    return { page: suffix === 'edit' ? 'edit' : 'show', name: third, id: fromSegment(id), parent: { name, id: fromSegment(second), key: nested.key } };
  }
  if (second === undefined) return home(name);
  if (third === undefined) return second === 'new' ? { page: 'new', name } : { page: 'show', name, id: fromSegment(second) };
  if (second === 'action') return { page: 'action', name, key: third };
  return third === 'edit' && second !== 'new' ? { page: 'edit', name, id: fromSegment(second) } : NOT_FOUND;
}
