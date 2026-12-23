import { useEffect, useState } from 'react';
import { endpoint, request, titleOf, type BreadcrumbLink, type Id, type Resource, type Row } from '../../api/api';
import { listPage } from '../list/listUrl';
import { readParent, withTrail } from './relatedTrail';
import { href } from '../../app/route';
import { segment } from '../../lib/ids.ts';

const empty = { links: [] as BreadcrumbLink[], trail: [] as string[], parent: undefined as string | undefined };

export function useRelatedBreadcrumbs(resource: string, id: Id | undefined, query: string, resources: Resource[]) {
  const [resolved, setResolved] = useState(empty);
  useEffect(() => {
    const trail = new URLSearchParams(query).getAll('via');
    setResolved(empty);
    if (!trail.length) return;
    let stale = false;

    async function load() {
      let child = resource;
      let record = id;
      const found: { resource: Resource; row: Row; reference: string }[] = [];
      for (const reference of trail.reverse()) {
        const parent = readParent(reference, child, resources);
        if (!parent || stale) break;
        const search = record === undefined ? '' : '?' + new URLSearchParams({ record: String(record) });
        const url = `${endpoint(parent.resource, parent.id)}/has_many/${child}/${parent.key}/parent${search}`;
        let row: Row;
        try {
          row = await request<Row>(url);
        } catch {
          // The row may have moved or become unreadable since the link was followed.
          break;
        }
        found.unshift({ resource: parent.resource, row, reference });
        child = parent.resource.name;
        record = row.id;
      }
      if (stale || !found.length) return;
      const links: BreadcrumbLink[] = [];
      const verified: string[] = [];
      let parent: string | undefined;
      for (const { resource, row, reference } of found) {
        parent = withTrail(href(`${resource.name}/${segment(row.id)}`), verified);
        links.push({ label: resource.label, href: listPage(resource.name) }, { label: titleOf(resource, row.id, row), href: parent });
        verified.push(reference);
      }
      setResolved({ links, trail: verified, parent });
    }

    void load();
    return () => { stale = true; };
  }, [resource, id, query, resources]);
  return resolved;
}
