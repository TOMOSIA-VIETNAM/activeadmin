import { useSyncExternalStore } from 'react';
import type { Field } from '../../api/api';

const align = {
  left: 'text-left',
  center: 'text-center',
  right: 'text-right',
} satisfies Record<NonNullable<Field['align']>, string>;

export function columnClass(field: Field): string {
  const numeric = ['number', 'money', 'aggregate'].includes(field.kind) && !field.bar;
  const placement = field.align ?? (numeric ? 'right' : undefined);
  return [columnVisibility(field), placement && align[placement], field.index_class].filter(Boolean).join(' ');
}

/** The column that says which record a row is: the first one of text, or that links to it. */
export function pinnedColumn(columns: Field[]): string | undefined {
  return columns.find((field) => !field.visible_from && (field.link_to_record || field.kind === 'text'))?.key;
}

export function columnData(field: Field): Record<string, string> {
  return Object.fromEntries(Object.entries(field.index_data ?? {}).map(([key, value]) => [`data-column-${key}`, value]));
}

const tableVisibility = {
  sm: 'hidden sm:table-cell',
  md: 'hidden md:table-cell',
  lg: 'hidden lg:table-cell',
  xl: 'hidden xl:table-cell',
  two_xl: 'hidden 2xl:table-cell',
} satisfies Record<NonNullable<Field['visible_from']>, string>;

export function columnVisibility(field: Field): string {
  return field.visible_from ? tableVisibility[field.visible_from] : '';
}

const searchVisibility = {
  sm: 'sm:hidden',
  md: 'md:hidden',
  lg: 'lg:hidden',
  xl: 'xl:hidden',
  two_xl: '2xl:hidden',
} satisfies Record<NonNullable<Field['visible_from']>, string>;

export function hiddenColumnSearch(field: Field): string {
  return field.visible_from ? searchVisibility[field.visible_from] : '';
}

/** Pick from the same columns the table can use, keeping the configured order. */
export function cardColumns(columns: Field[], keys: string[]): Field[] {
  const byKey = new Map(columns.map((field) => [field.key, field]));
  return keys.flatMap((key) => byKey.get(key) ?? []);
}

export function columnHeadings(fields: Field[]) {
  const headings = new Map<string, Field>();
  let heading: Field | undefined;
  for (const field of fields) {
    if (field.kind === 'heading') heading = field.on_index ? field : undefined;
    else if (field.on_index && heading) headings.set(field.key, heading);
  }
  return headings;
}

export function groupedColumns(columns: Field[], headings: Map<string, Field>, responsive = false) {
  const groups: { heading?: Field; fields: Field[] }[] = [];
  for (const field of columns) {
    const heading = headings.get(field.key);
    const previous = groups.at(-1);
    if (previous && previous.heading === heading &&
        (!responsive || previous.fields[0].visible_from === field.visible_from)) {
      previous.fields.push(field);
    } else {
      groups.push({ heading, fields: [field] });
    }
  }
  return groups;
}

const wide = () => window.matchMedia('(min-width: 40rem)');

function subscribe(onChange: () => void) {
  const media = wide();
  media.addEventListener('change', onChange);
  return () => media.removeEventListener('change', onChange);
}

export function useWideList(): boolean {
  return useSyncExternalStore(subscribe, () => wide().matches);
}
