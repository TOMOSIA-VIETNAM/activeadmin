/** The mount path emitted with the built page, or the dev server's base. */
export const panelBase = () => typeof document === 'undefined'
  ? '/admin'
  : document.documentElement?.dataset?.stationPath
    ?? document.querySelector?.('meta[name="station-path"]')?.getAttribute('content')
    ?? '/admin';

export const panelPath = (path = '') => path ? `${panelBase()}/${path}` : panelBase() || '/';

export const apiPath = (path: string) => panelPath(`api/${path}`);
