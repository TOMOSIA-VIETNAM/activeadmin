// Recent actions that repeat, gathered.

import type { RecentAction } from '../../api/api';

/** Neighbouring actions that did the same to the same record, newest first, with how many there were. */
export function recentRuns(items: RecentAction[]): { item: RecentAction; times: number }[] {
  const runs: { item: RecentAction; times: number }[] = [];
  for (const item of items) {
    const last = runs.at(-1);
    if (last && last.item.resource === item.resource && last.item.record === item.record &&
        last.item.action === item.action && last.item.label === item.label) {
      last.times += 1;
    } else {
      runs.push({ item, times: 1 });
    }
  }
  return runs;
}
