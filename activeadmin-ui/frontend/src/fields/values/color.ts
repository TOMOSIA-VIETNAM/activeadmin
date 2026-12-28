// A color kept as `#rrggbb`.

const HEX = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i;

/** `text` as `#rrggbb` in lower case, or nothing if it isn't a hex color. The server's rule. */
export function hexOf(text: string): string | undefined {
  const found = HEX.exec(text.trim());
  if (!found) return undefined;
  const digits = found[1].toLowerCase();
  return `#${digits.length === 3 ? [...digits].map((c) => c + c).join('') : digits}`;
}
