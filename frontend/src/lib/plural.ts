/** Select the locale's cardinal wording, with the ordinary message as fallback. */
export function pluralMessage(key: string, count: string | number | undefined, locale: string, messages: Record<string, string>) {
  if (typeof count === 'number' && Number.isFinite(count) && Object.hasOwn(messages, `plurals.${key}.other`)) {
    const form = new Intl.PluralRules(locale).select(count);
    return messages[`plurals.${key}.${form}`] ?? messages[`plurals.${key}.other`];
  }
  return messages[key] ?? key;
}
