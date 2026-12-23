import type { Cluster } from '../api/api.ts';

/** The mount path emitted with the built page, or the dev server's base. */
export const panelBase = () => typeof document === 'undefined'
  ? '/admin'
  : document.documentElement?.dataset?.stationPath
    ?? document.querySelector?.('meta[name="station-path"]')?.getAttribute('content')
    ?? '/admin';

const mountPath = (path = '') => path ? `${panelBase()}/${path}` : panelBase() || '/';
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
export const apiPath = (path: string) => mountPath(`api/${path}`);
