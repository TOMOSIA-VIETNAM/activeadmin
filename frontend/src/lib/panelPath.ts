/** The mount path emitted with the built page, or the dev server's base. */
export const panelBase = () => typeof document === 'undefined'
  ? '/admin'
  : document.documentElement?.dataset?.stationPath
    ?? document.querySelector?.('meta[name="station-path"]')?.getAttribute('content')
    ?? '/admin';

/** The embed prefix, such as `embed`, when the station declared one. */
export const embedPrefix = () => typeof document === 'undefined'
  ? ''
  : document.documentElement?.dataset?.stationEmbed ?? '';

/** Where embed pages live, or empty when this station has no embed route. */
export const embedRoot = () => {
  const prefix = embedPrefix();
  if (!prefix) return '';
  const base = panelBase();
  return base ? `${base}/${prefix}` : `/${prefix}`;
};

/** Whether the current address is an embed page. */
export const inEmbed = () => {
  const root = embedRoot();
  if (!root || typeof location === 'undefined') return false;
  return location.pathname === root || location.pathname.startsWith(`${root}/`);
};

export const panelPath = (path = '') => path ? `${panelBase()}/${path}` : panelBase() || '/';

/** A panel page, kept under the embed prefix when that is where the user is. */
export const pagePath = (path = '') => {
  const root = inEmbed() ? embedRoot() : (panelBase() || '/');
  if (!path) return root === '/' ? '/' : root;
  return root === '/' ? `/${path}` : `${root}/${path}`;
};

export const apiPath = (path: string) => panelPath(`api/${path}`);
