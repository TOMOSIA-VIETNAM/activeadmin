import { panelStorageKey } from '../lib/panelPath.ts';
import { clearTenant } from './tenant.ts';

const TOKEN = 'station_token';
const PROOF = 'station_mfa';
const ORIGINAL = 'station_impersonator_token';
const ORIGINAL_PROOF = 'station_impersonator_mfa';
export let hostSession = false;
export const session = {
  useHost: () => { hostSession = true; },
  get: () => localStorage.getItem(panelStorageKey(TOKEN)),
  set: (token: string) => localStorage.setItem(panelStorageKey(TOKEN), token),
  /** What the server gave for the second step of this sign-in. */
  proof: () => localStorage.getItem(panelStorageKey(PROOF)),
  setProof: (proof: string) => localStorage.setItem(panelStorageKey(PROOF), proof),
  beginImpersonation: (token: string) => {
    const current = localStorage.getItem(panelStorageKey(TOKEN));
    if (current) localStorage.setItem(panelStorageKey(ORIGINAL), current);
    const proof = localStorage.getItem(panelStorageKey(PROOF));
    if (proof) localStorage.setItem(panelStorageKey(ORIGINAL_PROOF), proof);
    localStorage.removeItem(panelStorageKey(PROOF));
    localStorage.setItem(panelStorageKey(TOKEN), token);
  },
  endImpersonation: () => {
    const original = localStorage.getItem(panelStorageKey(ORIGINAL));
    const proof = localStorage.getItem(panelStorageKey(ORIGINAL_PROOF));
    localStorage.removeItem(panelStorageKey(ORIGINAL));
    localStorage.removeItem(panelStorageKey(ORIGINAL_PROOF));
    if (original) localStorage.setItem(panelStorageKey(TOKEN), original);
    else localStorage.removeItem(panelStorageKey(TOKEN));
    if (proof) localStorage.setItem(panelStorageKey(PROOF), proof);
    else localStorage.removeItem(panelStorageKey(PROOF));
  },
  clear: () => {
    localStorage.removeItem(panelStorageKey(TOKEN));
    localStorage.removeItem(panelStorageKey(PROOF));
    localStorage.removeItem(panelStorageKey(ORIGINAL));
    localStorage.removeItem(panelStorageKey(ORIGINAL_PROOF));
    clearTenant();
  },
};
