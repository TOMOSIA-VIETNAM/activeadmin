// Where the panel is, by address: `/admin/{resource}` and so on. The server
// answers every one of them with the same page.

import { t } from '../lib/i18n.ts';
import type { NoticeContent } from '../api/api.ts';

/** Sent when another page of the panel is to be shown. */
export const NAVIGATED = 'stationmaster:navigated';

const BASE = '/admin';
/** What the server serves itself, so a link there is left to the browser. */
const SERVED = /^\/admin\/(api|static|pictures)\//;

/** The address of a page of the panel, as in `href('products/3')`. */
export const href = (path = '') => (path ? `${BASE}/${path}` : BASE);

/** The parts of the address after `/admin`, and its query. */
export const readRoute = () => ({
  parts: location.pathname.slice(BASE.length + 1).split('/'),
  query: location.search.slice(1),
});

const here = () => location.pathname + location.search;
const show = () => dispatchEvent(new Event(NAVIGATED));

/** The page that may have unsaved work: its address, and whether it does. */
let held: { at: string; unsaved: () => boolean } | undefined;

/** Ask before leaving this page while `unsaved` says so. Returns how to stop. */
export function guard(unsaved: () => boolean) {
  const page = { at: here(), unsaved };
  held = page;
  return () => {
    if (held === page) held = undefined;
  };
}

/** Whether to go ahead and leave, asking first if there's work to lose. */
export function mayLeave() {
  if (!held?.unsaved()) return true;
  if (!window.confirm(t('form.leave'))) return false;
  // Agreed once: whatever leaves next mustn't ask again.
  held = undefined;
  return true;
}

/** What to say on the page being opened. */
let carried: NoticeContent = '';
export const takeMessage = () => {
  const message = carried;
  carried = '';
  return message;
};

/** Whether `url` is a page of the panel, which opens without loading anew. */
const inPanel = (url: URL) =>
  url.origin === location.origin &&
  (url.pathname === BASE || url.pathname.startsWith(`${BASE}/`)) &&
  // A `#` link points within a page, or is an old address, handled below.
  !url.hash &&
  !SERVED.test(url.pathname);

/** Open a panel page with a message, or reopen the current page when requested. */
export function go(to: string, message: NoticeContent = '', { revisit = false } = {}) {
  const samePage = to === here();
  if ((samePage && !revisit) || !mayLeave()) return;
  carried = message;
  if (!samePage) history.pushState(null, '', to);
  else if (location.hash) history.replaceState(history.state, '', to);
  window.scrollTo(0, 0);
  show();
}

/** Go where an action sends the user: in the panel, or away from it. */
export function follow(to: string, message: NoticeContent, options?: { revisit?: boolean }) {
  const url = new URL(to, location.href);
  if (inPanel(url)) {
    go(url.pathname + url.search, message, options);
  } else if (options?.revisit && url.origin === location.origin && url.pathname + url.search === here()) {
    // A fragment alone would not reopen the form with its saved values.
    if (!mayLeave()) return;
    history.replaceState(history.state, '', url);
    location.reload();
  } else {
    location.assign(url);
  }
}

/** Addresses used to be `/admin#/products`: saved links still work. */
const oldAddress = () => (location.hash.startsWith('#/') ? href(location.hash.slice(2)) : undefined);

/** Open links within the panel without loading the page again. */
export function watchLinks() {
  const old = oldAddress();
  if (old) history.replaceState(null, '', old);
  let previous = { page: here(), hash: location.hash };
  const remember = () => { previous = { page: here(), hash: location.hash }; };
  window.addEventListener(NAVIGATED, remember);
  window.addEventListener('hashchange', () => {
    const to = oldAddress();
    if (!to) return remember();
    const stay = held?.at;
    if (!mayLeave()) return history.replaceState(null, '', stay!);
    history.replaceState(null, '', to);
    show();
  });

  // Back and Forward. The address has changed already, so staying puts it back.
  window.addEventListener('popstate', () => {
    // An old address: `hashchange` sees to it.
    if (oldAddress()) return;
    const stay = held?.at;
    // Only a `#` within the page.
    if (stay === here() || (previous.page === here() && previous.hash !== location.hash)) return remember();
    if (!mayLeave()) return history.pushState(null, '', stay!);
    show();
  });

  // Reloading, closing the tab, or following a link out of the panel.
  window.addEventListener('beforeunload', (e) => {
    if (held?.unsaved()) e.preventDefault();
  });

  document.addEventListener('click', (e) => {
    // A new tab or window is the browser's business.
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const link = (e.target as Element).closest?.('a[href]') as HTMLAnchorElement | null;
    if (!link || (link.target && link.target !== '_self') || link.hasAttribute('download')) return;
    const url = new URL(link.href);
    if (!inPanel(url)) return;
    e.preventDefault();
    go(url.pathname + url.search);
  });
}
