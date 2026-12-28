/** Counts of a list, by field and then by choice. A missing choice matched nothing. */
export type FacetCounts = Record<string, Record<string, number>>;

/** Query keys that change which page is shown, not how many rows match. */
const PAGE = ['page', 'per_page', 'sort', 'dir', 'cards', 'summaries'];

/**
 * The part of a list query that changes how many rows a choice would leave:
 * search, filters, scope, trash and the date bar.
 */
export function facetSearch(params: URLSearchParams): string {
  const kept = new URLSearchParams();
  for (const [key, value] of params) {
    if (value && !PAGE.includes(key)) kept.append(key, value);
  }
  kept.sort();
  return kept.toString();
}

/**
 * Choice labels with their counts. Until the counts arrive, the labels stay
 * as declared. A choice the count left out matched no row, so it reads zero.
 */
export function withCounts<T extends { value: string; label: string }>(
  options: T[],
  counts: Record<string, number> | undefined,
  labelOf: (label: string, count: number) => string,
): T[] {
  if (!counts) return options;
  return options.map((option) => ({
    ...option,
    label: labelOf(option.label, counts[option.value] ?? 0),
  }));
}
