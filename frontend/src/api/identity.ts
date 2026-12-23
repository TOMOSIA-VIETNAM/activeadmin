// Who a stored token signs in. Tabs share the token, so one tab signing out,
// in or impersonating changes who another one acts as.

const decoded = (part: string) => JSON.parse(atob(part.replace(/-/g, '+').replace(/_/g, '/')));

/** Whom `token` says it signs in, or `undefined` if it doesn't say. */
export function subjectOf(token: string): string | undefined {
  try {
    if (token.startsWith('impersonate.')) {
      const { target, admin } = decoded(token.split('.')[1]);
      return `as:${JSON.stringify([target, admin])}`;
    }
    const parts = token.split('.');
    if (parts.length !== 3) return undefined;
    const claims = decoded(parts[1]);
    const subject = claims.pid ?? claims.sub;
    return subject == null ? undefined : `user:${subject}`;
  } catch {
    return undefined;
  }
}

/** Equal for two tokens of the same sign-in; a token that says nothing is only itself. */
export const identityOf = (token: string | null) =>
  token === null ? 'none' : subjectOf(token) ?? `token:${token}`;

/**
 * Whether the tab, which was showing `pinned`, would now write as someone
 * else. With no token and no host session the server refuses anyway.
 */
export const movedUnder = (pinned: string | undefined, token: string | null, host: boolean) =>
  pinned !== undefined && (token !== null || host) && identityOf(token) !== pinned;

/** Whether `token` is for who was `pinned`; `undefined` if the tokens don't tell. */
export function sameSubject(pinned: string | undefined, token: string | null): boolean | undefined {
  const subject = token === null ? undefined : subjectOf(token);
  if (pinned === undefined || pinned === 'none' || pinned.startsWith('token:') || subject === undefined) return undefined;
  return subject === pinned;
}
