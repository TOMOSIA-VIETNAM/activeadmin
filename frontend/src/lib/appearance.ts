import { useSyncExternalStore } from 'react';
import { panelStorageKey } from './panelPath.ts';

export type Scheme = 'auto' | 'light' | 'dark';

export type Appearance = {
  scheme: Scheme;
  locked: boolean;
  logo?: string | null;
  logo_dark?: string | null;
  logo_mobile?: string | null;
};

const KEY = 'activeadmin_theme';
const MEDIA = '(prefers-color-scheme: dark)';
let appearance: Appearance = { scheme: 'light', locked: false };

export function setAppearance(config?: Appearance) {
  if (!config) return;
  appearance = config;
  let chosen = config.scheme;
  try {
    const stored = localStorage.getItem(panelStorageKey(KEY));
    if (!config.locked && (stored === 'light' || stored === 'dark' || stored === 'auto')) chosen = stored;
  } catch {
    // The configured scheme works without storage.
  }
  document.documentElement.dataset.theme = chosen;
}

export const panelAppearance = () => appearance;

export function chooseScheme(scheme: Scheme) {
  if (appearance.locked) return;
  document.documentElement.dataset.theme = scheme;
  try {
    localStorage.setItem(panelStorageKey(KEY), scheme);
  } catch {
    // Keep the selection for this document when storage is blocked.
  }
}

function watch(change: () => void) {
  const os = matchMedia(MEDIA);
  os.addEventListener('change', change);
  const observer = new MutationObserver(change);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  return () => {
    os.removeEventListener('change', change);
    observer.disconnect();
  };
}

function currentScheme(): Scheme {
  const selected = document.documentElement.dataset.theme;
  return selected === 'dark' || selected === 'auto' ? selected : 'light';
}

export function useScheme() {
  return useSyncExternalStore(watch, currentScheme);
}

export function useDark() {
  return useSyncExternalStore(watch, () => {
    const theme = currentScheme();
    return theme === 'dark' || (theme === 'auto' && matchMedia(MEDIA).matches);
  });
}
