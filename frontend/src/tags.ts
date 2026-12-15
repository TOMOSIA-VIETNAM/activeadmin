// Taking in what's typed as tags.

/**
 * `tags` with those in `text` added, which `,` separates. Blanks and repeats
 * are left out, as is anything not in `only`, when there is one.
 */
export function addTags(tags: string[], text: string, only?: string[]): string[] {
  const added = [...tags];
  for (const tag of text.split(',').map((part) => part.trim())) {
    if (tag && !added.includes(tag) && (!only || only.includes(tag))) added.push(tag);
  }
  return added;
}
