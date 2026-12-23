export type Target = { resource: string; label: string };
export type ReferenceField = {
  key: string;
  label: string;
  kind: string;
  columns: string[];
  targets: Target[];
  views: ('index' | 'show' | 'form')[];
  required: boolean;
  readonly: boolean;
  sortable: boolean;
  searchable: boolean;
  filterable: boolean;
};
export type Named = { key: string; label: string };
export type ReferenceAction = Named & {
  requires: 'read' | 'create' | 'update' | 'delete';
  destructive: boolean;
  standalone: boolean;
};
export type ReferenceResource = Named & {
  description: string | null;
  group: string | null;
  cluster: string | null;
  table: string | null;
  singleton: boolean;
  discriminator: { column: string; value: string } | null;
  fields: ReferenceField[];
  actions: ReferenceAction[];
  filters: Named[];
  scopes: Named[];
  related: (Target & { kind: 'has_many' | 'has_one'; key: string })[];
};

/** Ignores case and accents, so "don hang" finds "Đơn hàng". */
const fold = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replaceAll('đ', 'd');

/**
 * The resources whose name matches, whole; of the others, those with a field
 * that matches, showing only those fields.
 */
export function search(resources: ReferenceResource[], query: string): ReferenceResource[] {
  const wanted = fold(query.trim());
  if (!wanted) return resources;
  const matches = (...texts: (string | null)[]) => texts.some((text) => text && fold(text).includes(wanted));
  return resources.flatMap((resource) => {
    if (matches(resource.key, resource.label, resource.table)) return [resource];
    const fields = resource.fields.filter((field) => matches(field.key, field.label, field.kind, ...field.columns));
    return fields.length ? [{ ...resource, fields }] : [];
  });
}
