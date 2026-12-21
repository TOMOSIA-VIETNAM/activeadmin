/** The mount path emitted with the built page, or the dev server's base. */
export const panelBase = () => typeof document === 'undefined'
  ? '/admin'
  : document.documentElement?.dataset?.stationmasterPath
    ?? document.querySelector?.('meta[name="stationmaster-path"]')?.getAttribute('content')
    ?? '/admin';

export const panelPath = (path = '') => path ? `${panelBase()}/${path}` : panelBase() || '/';

export const apiPath = (path: string) => panelPath(`api/${path}`);
