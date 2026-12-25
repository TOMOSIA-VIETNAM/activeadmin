import { panelStorageKey } from './panelPath.ts';

// What the user chose about how the panel looks, kept in the browser for next
// time. If the browser won't keep it (private mode, no room), it is only
// forgotten.

/** The part of `Storage` that is used, so a test can give its own. */
export type Place = Pick<Storage, 'getItem' | 'setItem'>;

const PREFIX = 'activeadmin_';

const browser = (): Place | undefined => {
  try {
    return localStorage;
  } catch {
    return undefined;
  }
};

export function recall(key: string, place: Place | undefined = browser()): string | null {
  try {
    return place?.getItem(panelStorageKey(PREFIX + key)) ?? null;
  } catch {
    return null;
  }
}

export function remember(key: string, value: string, place: Place | undefined = browser()) {
  try {
    place?.setItem(panelStorageKey(PREFIX + key), value);
  } catch {
    // Not kept; the panel works the same.
  }
}

/** A list of words kept under `key`, such as the menu's groups that are folded. */
export function recallList(key: string, place?: Place): string[] {
  try {
    const list: unknown = JSON.parse(recall(key, place) ?? '[]');
    return Array.isArray(list) ? list.filter((item): item is string => typeof item === 'string') : [];
  } catch {
    return [];
  }
}

export const rememberList = (key: string, list: string[], place?: Place) => remember(key, JSON.stringify(list), place);

/** `list` with `item` in it if it wasn't, and without it if it was. */
export const toggled = (list: string[], item: string) =>
  list.includes(item) ? list.filter((other) => other !== item) : [...list, item];
