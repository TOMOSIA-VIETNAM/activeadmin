import { apiPath } from './panelPath.ts';
// Actions running in the background (`CustomAction::in_background`): what
// they have got through, polled from the server while any is running. It lives
// outside the pages, so progress stays on screen as the user moves about.
import { useSyncExternalStore } from 'react';
import { request } from '../api/api';
import type { Job } from './jobProgress';

export { fraction } from './jobProgress';
export type { Job } from './jobProgress';

/** How often to ask while something runs, in milliseconds. */
const EVERY = 1000;

let jobs: Job[] = [];
/** Finished before this page saw them run, or put away by the user. */
const hidden = new Set<string>();
/** Which were running when last asked, to notice when one stops. */
let running = new Set<string>();
let first = true;
// Goes up each time a job stops, for lists to load again.
let settled = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let asking = false;
const listeners = new Set<() => void>();

const publish = () => listeners.forEach((l) => l());
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** Ask the server how the jobs are doing, and again soon if any is running. */
export async function refresh() {
  if (asking) return;
  asking = true;
  try {
    const { jobs: now } = await request<{ jobs: Job[] }>(apiPath('jobs'));
    const nowRunning = new Set(now.filter((j) => j.status === 'running').map((j) => j.id));
    // What finished before this page ever saw it running isn't news.
    if (first) now.filter((j) => j.status !== 'running').forEach((j) => hidden.add(j.id));
    first = false;
    if ([...running].some((id) => !nowRunning.has(id))) settled += 1;
    running = nowRunning;
    jobs = now;
    publish();
  } catch {
    // The next time will tell.
  } finally {
    asking = false;
    clearTimeout(timer);
    if (running.size > 0) timer = setTimeout(refresh, EVERY);
  }
}

/** A job was just queued: show it, and follow it. */
export function follow(job: Job) {
  running.add(job.id);
  jobs = [job, ...jobs.filter((j) => j.id !== job.id)];
  first = false;
  publish();
  void refresh();
}

/** Ask the job to stop after the batch it is on. */
export async function cancel(id: string) {
  await request(apiPath(`jobs/${id}/cancel`), 'POST', {});
  await refresh();
}

/** Put a finished job away. */
export function dismiss(id: string) {
  hidden.add(id);
  publish();
}

let shown: Job[] = [];
const snapshot = () => {
  const now = jobs.filter((j) => !hidden.has(j.id));
  // The same list while nothing changed, as `useSyncExternalStore` needs.
  if (now.length !== shown.length || now.some((j, i) => j !== shown[i])) shown = now;
  return shown;
};

/** The jobs to show, the newest first. */
export const useJobs = () => useSyncExternalStore(subscribe, snapshot);

/** How many jobs have stopped since the page opened, so a list knows to load again. */
export const useJobsSettled = () => useSyncExternalStore(subscribe, () => settled);
