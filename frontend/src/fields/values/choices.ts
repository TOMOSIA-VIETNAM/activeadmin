import { useEffect, useState } from 'react';
import { type Choice, request, shortId } from '../../api/api';
import { joinIds } from '../../lib/ids.ts';

/** The most the server offers at once (`CHOICES` in `resource/relations/mod.rs`). */
export const AT_ONCE = 50;

/** `url` with more in its query. */
const asking = (url: string, more: Record<string, string>) =>
  `${url}${url.includes('?') ? '&' : '?'}${new URLSearchParams(more)}`;

export const nameOf = (choice: Choice) => String(choice.label ?? `#${shortId(choice.id)}`);

/**
 * The newest records a field can point to. `searchable` when there may be more
 * than these, so the user has to type to reach the rest.
 */
export function useChoices(url: string, onError: (e: unknown) => void) {
  const [loaded, setLoaded] = useState<{ url: string; choices: Choice[] }>();

  useEffect(() => {
    // The address changes with what the choices depend on: an older answer
    // mustn't replace a newer one.
    let stale = false;
    request<Choice[]>(url)
      .then((found) => !stale && setLoaded({ url, choices: found }))
      .catch((e) => !stale && onError(e));
    return () => {
      stale = true;
    };
  }, [url]);

  const first = loaded?.url === url ? loaded.choices : undefined;
  return { first, searchable: (first?.length ?? 0) >= AT_ONCE };
}

/** What matches `text`, asked for after a pause in typing. */
export function useMatches(url: string, text: string, onError: (e: unknown) => void) {
  const [loaded, setLoaded] = useState<{ url: string; choices: Choice[] }>();

  useEffect(() => {
    let stale = false;
    const timer = setTimeout(
      () => {
        request<Choice[]>(asking(url, { q: text }))
          .then((found) => !stale && setLoaded({ url, choices: found }))
          .catch((error) => !stale && onError(error));
      },
      text ? 250 : 0,
    );
    // A slow answer to earlier text mustn't replace a newer one.
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [url, text]);

  return loaded?.url === url ? loaded.choices : undefined;
}

/** The records with these ids, including any too old to be offered. */
export function useNamed(url: string, ids: string[], known: Choice[], onError: (e: unknown) => void) {
  const [named, setNamed] = useState<Choice[]>([]);
  const has = (id: string) => [...named, ...known].some((c) => String(c.id) === id);
  const missing = joinIds(ids.filter((id) => !has(id)));

  useEffect(() => {
    if (!missing) return;
    request<Choice[]>(asking(url, { ids: missing }))
      .then((found) => setNamed((all) => [...all, ...found]))
      .catch(onError);
  }, [url, missing]);

  return (id: string) => {
    const found = [...named, ...known].find((c) => String(c.id) === id);
    return found ? nameOf(found) : `#${shortId(id)}`;
  };
}
