import type { Cluster } from '../api/api.ts';

/** The mount path emitted with the built page, or the dev server's base. */
export const panelBase = () => typeof document === 'undefined'
  ? '/admin'
  : document.documentElement?.dataset?.activeadminPath
    ?? document.querySelector?.('meta[name="activeadmin-path"]')?.getAttribute('content')
    ?? '/admin';

/** The embed prefix, such as `embed`, when the panel declared one. */
export const embedPrefix = () => typeof document === 'undefined'
  ? ''
  : document.documentElement?.dataset?.activeadminEmbed ?? '';

/** Where embed pages live, or empty when this panel has no embed route. */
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

const mountPath = (path = '') => path ? `${panelBase()}/${path}` : panelBase() || '/';
/** Scope browser state by mount path, preserving the original /admin keys. */
export function panelStorageKey(key: string) {
  const base = panelBase();
  return base === '/admin' ? key : `activeadmin_panel:${base}:${key}`;
}

export const clusterPath = (key: string) => `_clusters/${encodeURIComponent(key)}`;

let clustered = new Map<string, string>();

export function setResourceClusters(clusters: Cluster[] = []) {
  clustered = new Map(clusters.flatMap(({ key, resources }) => resources.map((name) => [name, clusterPath(key)])));
}

export function clusteredPath(path: string) {
  const resource = path.split(/[/?#]/, 1)[0];
  const prefix = clustered.get(resource);
  return prefix ? `${prefix}/${path}` : path;
}

export const panelPath = (path = '') => mountPath(clusteredPath(path));

/** A panel page, kept under the embed prefix when that is where the user is. */
export const pagePath = (path = '') => {
  const next = clusteredPath(path);
  if (!inEmbed()) return mountPath(next);
  const root = embedRoot();
  return next ? `${root}/${next}` : root;
};

export const apiPath = (path: string) => mountPath(`api/${path}`);
