// Choices listed under headings. The server keeps those of a group together.

export type Grouped<T> = { group?: string; options: T[] };

/** `options` in runs that share a heading; those with none are on their own. */
export function inGroups<T extends { group?: string }>(options: T[]): Grouped<T>[] {
  const runs: Grouped<T>[] = [];
  for (const option of options) {
    const last = runs[runs.length - 1];
    if (last && last.group === option.group) last.options.push(option);
    else runs.push({ group: option.group, options: [option] });
  }
  return runs;
}
