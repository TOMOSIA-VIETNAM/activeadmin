import { useSyncExternalStore } from 'react';
import type { Field } from '../../api/api';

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

const wide = () => window.matchMedia('(min-width: 40rem)');

function subscribe(onChange: () => void) {
  const media = wide();
  media.addEventListener('change', onChange);
  return () => media.removeEventListener('change', onChange);
}

export function useWideList(): boolean {
  return useSyncExternalStore(subscribe, () => wide().matches);
}
