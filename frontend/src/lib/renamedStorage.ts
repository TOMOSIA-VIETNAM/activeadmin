import { panelBase } from './panelPath.ts';

// What the browser keeps was named `station…` before, `activeadmin…` now. Move
// it once, so nobody is signed out or loses their settings. Only this panel's:
// another on the same site may still use the old names.

/** Who is signed in. These say so together, so they move together. */
const SESSION = ['_token', '_mfa', '_impersonator_token', '_impersonator_mfa'];

function move(place: Storage, base: string) {
  const [from, to] = base === '/admin'
    ? ['station', 'activeadmin']
    : [`station_panel:${base}:station`, `activeadmin_panel:${base}:activeadmin`];
  const signedIn = SESSION.some((name) => place.getItem(to + name) !== null);
  const old = Object.keys(place).filter((key) =>
    key.startsWith(from) && /^[_.]/.test(key.slice(from.length)) && !(base === '/admin' && key.startsWith('station_panel:')));
  for (const key of old) {
    const name = key.slice(from.length);
    const value = place.getItem(key);
    // Removed first: a full storage has no room for both.
    place.removeItem(key);
    const known = SESSION.includes(name) ? signedIn : place.getItem(to + name) !== null;
    if (value !== null && !known) place.setItem(to + name, value);
  }
}

export function moveOldNames(base = panelBase()) {
  for (const place of [() => localStorage, () => sessionStorage]) {
    try {
      move(place(), base);
    } catch {
      // The browser keeps nothing; there is nothing to move.
    }
  }
}

moveOldNames();
