// The server sends a whole number beyond 2^53 as a string of digits, which
// `Number` would round. Keep it as it came.

export const isBig = (value: unknown): value is string =>
  typeof value === 'string' && /^-?\d{16,}$/.test(value) && !Number.isSafeInteger(Number(value));

/** A number as the user's language writes it, big ones to the last digit. */
export const showNumber = (value: unknown, locale: string, options?: Intl.NumberFormatOptions) =>
  isBig(value)
    ? new Intl.NumberFormat(locale, options).format(BigInt(value))
    : Number(value).toLocaleString(locale, options);
