import type { Id, Resource } from '../../api/api.ts';
import type { RecordParent } from '../../app/place.ts';
import { apiPath, panelPath } from '../../lib/panelPath.ts';

/** Add a navigation trail without losing parameters such as copy or prefilled fields. */
export function withTrail(path: string, trail: string[]): string {
  if (!trail.length) return path;
  const [address, search] = path.split('?', 2);
  const query = new URLSearchParams(search);
  for (const parent of trail) query.append('via', parent);
  return `${address}?${query}`;
}

/** Context supplied by the address, independent of any via query string. */
export function nestedRecord(resource: Resource, id: Id, parent: RecordParent) {
  const base = `${parent.name}/${encodeURIComponent(parent.id)}`;
  const child = `${resource.name}/${encodeURIComponent(id)}`;
  return {
    path: panelPath(`${base}/${child}`),
    back: panelPath(base),
    url: apiPath(`resources/${base}/children/${child}`),
    query: new URLSearchParams({ via: `${parent.name}/${parent.id}/${parent.key}` }).toString(),
  };
}

export function relatedRecordPath(resource: Resource, id: Id, trail: string[], edit = false) {
  const suffix = edit ? '/edit' : '';
  const [name, owner, key, ...rest] = (trail.at(-1) ?? '').split('/');
  if (!rest.length && owner && resource.nested_in?.resource === name && resource.nested_in?.key === key) {
    return nestedRecord(resource, id, { name, id: owner, key }).path + suffix;
  }
  return withTrail(panelPath(`${resource.name}/${id}${suffix}`), trail);
}

/** A new form's trail must end at the parent that filled its foreign key. */
export function formTrail(search: string, parent?: string): string {
  const query = new URLSearchParams(search);
  if (parent && query.getAll('via').at(-1) === parent) return search;

  query.delete('via');
  // Older links carried only the prefilled foreign key and resource.
  if (parent) query.append('via', parent);
  return query.toString();
}

export function readParent(reference: string, child: string, resources: Resource[]) {
  const [name, id, key, ...rest] = reference.split('/');
  if (rest.length || !id || !key || !/^[A-Za-z0-9_-]+$/.test(id)) return;
  const resource = resources.find(r => r.name === name && [...r.has_many, ...(r.has_one ?? [])].some(m => m.resource === child && m.key === key));
  if (resource) return { resource, id, key };
}
