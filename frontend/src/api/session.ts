import { panelStorageKey } from '../lib/panelPath.ts';
import { clearTenant } from './tenant.ts';
import { identityOf, movedUnder } from './identity.ts';

const TOKEN = 'activeadmin_token';
const PROOF = 'activeadmin_mfa';
const ORIGINAL = 'activeadmin_impersonator_token';
const ORIGINAL_PROOF = 'activeadmin_impersonator_mfa';
export let hostSession = false;
/** Who this tab is showing. */
let pinned: string | undefined;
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
  pin: () => { pinned = identityOf(session.get()); },
  pinned: () => pinned,
  /** Whether another tab changed who this one would act as. */
  moved: (): boolean => movedUnder(pinned, session.get(), hostSession),
  /** Whether a change of this stored key can change that. `null` is all of them. */
  holdsToken: (key: string | null) => key === null || key === panelStorageKey(TOKEN),
  /** A host session stores a token only while impersonating. */
  impersonating: (): boolean => localStorage.getItem(panelStorageKey(ORIGINAL)) !== null || (hostSession && session.get() !== null),
  clear: () => {
    pinned = undefined;
    localStorage.removeItem(panelStorageKey(TOKEN));
    localStorage.removeItem(panelStorageKey(PROOF));
    localStorage.removeItem(panelStorageKey(ORIGINAL));
    localStorage.removeItem(panelStorageKey(ORIGINAL_PROOF));
    clearTenant();
  },
};
