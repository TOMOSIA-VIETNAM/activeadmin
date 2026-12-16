/** What a translatable field holds: a text for each of its languages. */
export type Translations = Record<string, string>;

/** The texts in `value`, whatever shape it came in: only the strings. */
export function translationsOf(value: unknown): Translations {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return {};
  return Object.fromEntries(Object.entries(value).filter(([, text]) => typeof text === 'string')) as Translations;
}

/** Whether a language of the field holds something. */
export const filled = (value: unknown, language: string) => (translationsOf(value)[language] ?? '').trim() !== '';

/**
 * The text to show a reader of `wanted` (`vi`, or `vi-VN`): theirs, else the
 * field's default language (its first), else the first language that has
 * anything, else whatever the value holds.
 */
export function pickTranslation(value: unknown, languages: string[], wanted: string): string {
  const texts = translationsOf(value);
  const has = (language: string | undefined) => (language !== undefined && (texts[language] ?? '').trim() !== '' ? texts[language] : undefined);
  const base = wanted.split('-')[0];
  return (
    has(languages.find((l) => l === wanted)) ??
    has(languages.find((l) => l === base)) ??
    has(languages[0]) ??
    languages.map(has).find((text) => text !== undefined) ??
    Object.values(texts).find((text) => text.trim() !== '') ??
    ''
  );
}
