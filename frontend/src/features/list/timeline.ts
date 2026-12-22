import { toInput } from '../../lib/datetime.ts';

type DateColumn = { field: string; kind: 'date' | 'datetime' };
type Dated = { _hidden?: readonly string[] } & Record<string, unknown>;

/** Use the panel's local day for timed events and keep date-only values as written. */
export function timelineGroups<T extends Dated>(rows: readonly T[], { field, kind }: DateColumn, zone?: string | null) {
  const days = new Map<string, T[]>();
  const undated: T[] = [];
  for (const row of rows) {
    const raw = row._hidden?.includes(field) ? undefined : row[field];
    const day = typeof raw !== 'string' ? '' : kind === 'datetime' ? toInput(raw, zone).split('T')[0]
      : /^\d{4}-\d{2}-\d{2}$/.test(raw) ? raw : '';
    if (!day) {
      undated.push(row);
      continue;
    }
    const group = days.get(day);
    if (group) group.push(row);
    else days.set(day, [row]);
  }
  if (undated.length) days.set('', undated);
  return days;
}
