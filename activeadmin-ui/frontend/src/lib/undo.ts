// Deletes held back for a few seconds, so the user can take one back
// (`Resource::undoable_delete`). Nothing is sent until the time is up; closing
// the tab sends what is still held. It lives outside the pages: the user may
// leave the page they deleted from, and the delete still happens on time.
import { useSyncExternalStore } from 'react';

/** What the user sees of a held delete. */
export type Held = {
  key: number;
  resource: string;
  ids: string[];
  message: string;
  /** The request is on its way: too late to undo. */
  sending: boolean;
};

type Entry = Held & {
  timer: ReturnType<typeof setTimeout>;
  /** `leaving`: the page is closing, so the request has to outlive it. */
  send: (leaving: boolean) => Promise<void>;
  failed: (error: unknown) => void;
  /** Settles once a request under way has been answered. */
  sent?: Promise<void>;
};

let last = 0;
const held = new Map<number, Entry>();
let snapshot: Held[] = [];
// Goes up each time a delete has been answered, for lists to load again.
let settled = 0;
const listeners = new Set<() => void>();

const publish = () => {
  snapshot = [...held.values()].map(({ key, resource, ids, message, sending }) => ({ key, resource, ids, message, sending }));
  listeners.forEach((listener) => listener());
};
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

function sendNow(entry: Entry, leaving = false): Promise<void> {
  entry.sent ??= deliver(entry, leaving);
  return entry.sent;
}

async function deliver(entry: Entry, leaving: boolean) {
  clearTimeout(entry.timer);
  entry.sending = true;
  publish();
  try {
    await entry.send(leaving);
  } catch (error) {
    entry.failed(error);
  } finally {
    held.delete(entry.key);
    settled += 1;
    publish();
  }
}

type Hold = {
  resource: string;
  ids: string[];
  /** What the user is told they did. */
  message: string;
  seconds: number;
  send: Entry['send'];
  failed: Entry['failed'];
};

/** Delay `send` by `seconds`, unless [`undo`] is called first. */
export function hold({ seconds, ...rest }: Hold): number {
  const key = (last += 1);
  const entry: Entry = { ...rest, key, sending: false, timer: setTimeout(() => void sendNow(entry), seconds * 1000) };
  held.set(key, entry);
  publish();
  return key;
}

/** Take a delete back: it is never sent. */
export function undo(key: number) {
  const entry = held.get(key);
  if (!entry || entry.sending) return;
  clearTimeout(entry.timer);
  held.delete(key);
  publish();
}

/** Send what is held now: the page is going away. */
export function sendAll() {
  [...held.values()].forEach((entry) => void sendNow(entry, true));
}

addEventListener('pagehide', sendAll);

/** Send what is held and wait for the answers: the session is about to change. */
export async function flush() {
  await Promise.all([...held.values()].map((entry) => sendNow(entry)));
}

/** What is held, for the messages. */
export const useHeld = () => useSyncExternalStore(subscribe, () => snapshot);

/** How many held deletes have been answered, so a list knows to load again. */
export const useSettled = () => useSyncExternalStore(subscribe, () => settled);

const NONE = new Set<string>();

/** The ids of `resource` held back, which the list leaves out. */
export function hiddenIds(all: Held[], resource: string): Set<string> {
  const ids = all.filter((h) => h.resource === resource).flatMap((h) => h.ids);
  return ids.length ? new Set(ids) : NONE;
}
