// Where the panel is, by address: `/admin/{resource}` and so on. The server
// answers every one of them with the same page.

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

/** Open another page of the panel. */
export function go(to: string) {
  if (to === location.pathname + location.search) return;
  history.pushState(null, '', to);
  window.scrollTo(0, 0);
  dispatchEvent(new PopStateEvent('popstate'));
}

/** Addresses used to be `/admin#/products`: saved links still work. */
const oldAddress = () => (location.hash.startsWith('#/') ? href(location.hash.slice(2)) : undefined);

/** Open links within the panel without loading the page again. */
export function watchLinks() {
  const old = oldAddress();
  if (old) history.replaceState(null, '', old);
  window.addEventListener('hashchange', () => {
    const to = oldAddress();
    if (!to) return;
    history.replaceState(null, '', to);
    dispatchEvent(new PopStateEvent('popstate'));
  });

  document.addEventListener('click', (e) => {
    // A new tab or window is the browser's business.
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const link = (e.target as Element).closest?.('a[href]') as HTMLAnchorElement | null;
    if (!link || (link.target && link.target !== '_self') || link.hasAttribute('download')) return;
    const url = new URL(link.href);
    const ours = url.pathname === BASE || url.pathname.startsWith(`${BASE}/`);
    // A `#` link points within a page, or is an old address, handled above.
    if (url.origin !== location.origin || !ours || url.hash || SERVED.test(url.pathname)) return;
    e.preventDefault();
    go(url.pathname + url.search);
  });
}
