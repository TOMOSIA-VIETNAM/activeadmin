import type { Resource } from '../../api/api.ts';

/** Add a navigation trail without losing parameters such as copy or prefilled fields. */
export function withTrail(path: string, trail: string[]): string {
  if (!trail.length) return path;
  const [address, search] = path.split('?', 2);
  const query = new URLSearchParams(search);
  for (const parent of trail) query.append('via', parent);
  return `${address}?${query}`;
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
  if (rest.length || !id || !key || !/^[0-9a-f-]+$/i.test(id)) return;
  const resource = resources.find(r => r.name === name && [...r.has_many, ...(r.has_one ?? [])].some(m => m.resource === child && m.key === key));
  if (resource) return { resource, id, key };
}
