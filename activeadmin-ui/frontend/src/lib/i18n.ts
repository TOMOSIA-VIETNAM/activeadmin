import { panelStorageKey } from './panelPath.ts';
import { pluralMessage } from './plural.ts';
import type { Appearance } from './appearance';

export type Locale = {
  appearance?: Appearance;
  title: string;
  locale: string;
  direction?: 'ltr' | 'rtl';
  tenancy?: boolean;
  auth?: { login: string; logout: string } | null;
  locales: { code: string; name: string }[];
  messages: Record<string, string>;
};

const CHOICE = 'activeadmin_locale';

// `?locale=en` is a choice too: remember it.
const fromUrl = new URLSearchParams(location.search).get('locale');
if (fromUrl) localStorage.setItem(panelStorageKey(CHOICE), fromUrl);

/** The language the user picked, if any. The server decides otherwise. */
export const chosenLocale = () => localStorage.getItem(panelStorageKey(CHOICE));

/** Switch language. Reloads, so every label comes back translated. */
export function chooseLocale(code: string) {
  localStorage.setItem(panelStorageKey(CHOICE), code);
  const url = new URL(location.href);
  url.searchParams.delete('locale');
  // Changing only the hash wouldn't reload, so replace then reload.
  history.replaceState(null, '', url);
  location.reload();
}

let current: Locale = { title: 'Admin', locale: 'en', locales: [], messages: {} };

/** Set once, before anything that shows text is rendered. */
export function setLocale(next: Locale) {
  current = next;
  document.documentElement.lang = next.locale;
  document.documentElement.dir = next.direction ?? 'ltr';
  document.title = next.title;
}

/** The name of the app, as the server sends it. */
export const appTitle = () => current.title;
export const locale = () => current.locale;
export const rtl = () => current.direction === 'rtl';
export const locales = () => current.locales;

type RecordMessage = 'created' | 'updated' | 'deleted' | 'trashed' | 'create_failed' | 'update_failed' | 'delete_failed';

/** Wording for one record operation, with a resource override if supplied. */
export function recordMessage(resource: string, key: RecordMessage) {
  return current.messages[`resources.${resource}.messages.${key}`] ?? t(`record_messages.${key}`);
}

/** Look up `key`, filling in each `%{name}` placeholder. */
export function t(key: string, values: Record<string, string | number> = {}) {
  return Object.entries(values).reduce(
    (text, [name, value]) => text.replaceAll(`%{${name}}`, String(value)),
    pluralMessage(key, values.count, current.locale, current.messages),
  );
}
