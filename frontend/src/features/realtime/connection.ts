/** The one stream of this tab, shared by whatever on the page watches records. */
import { ApiError, openStream } from '../../api/api';
import { apiPath } from '../../lib/panelPath';
import { ageOf, uncovered, hiddenDelay, readEvents, retryDelay, type StreamEvent, type Watched, watchList } from '../../lib/realtime';

/** Records that changed, or `stale` when some may have without being told. */
export type Heard = string[] | 'stale';
/** `asOf` is when what is watched was asked for, by `performance.now()`. */
type Watch = Watched & { heard: (heard: Heard) => void; asOf: number };

const watches = new Set<Watch>();
let stream: AbortController | undefined;
/** What the open stream asked for. */
let asked = '';
let soon: ReturnType<typeof setTimeout> | undefined;
let retry: ReturnType<typeof setTimeout> | undefined;
let hiding: ReturnType<typeof setTimeout> | undefined;
let failures = 0;
/** When the last stream stopped listening, until another is. */
let lost: number | undefined;
/** What a stream has been listening for. */
let covered = new Set<Watch>();
/** Something may have been missed, to be said once listening again. */
let missed = false;
/** Why there's no stream for now. */
let paused: 'hidden' | 'replaced' | 'refused' | undefined;

const tell = (heard: Heard) => watches.forEach((watch) => watch.heard(heard));

function stop() {
  clearTimeout(retry);
  if (stream) lost ??= performance.now();
  stream?.abort();
  stream = undefined;
}

function sync() {
  if (!watches.size) return stop();
  if (paused) return;
  const body = JSON.stringify({ watch: watchList(watches) });
  if (stream && body === asked) return;
  stop();
  asked = body;
  stream = new AbortController();
  // What changed since the page asked, or since the last stream stopped.
  const age = ageOf(performance.now(), uncovered(watches, covered, lost));
  void listen(stream, { ...JSON.parse(body), age }, new Set(watches));
}

/** Sync once the page has settled on what it shows. */
function schedule(delay = 100) {
  clearTimeout(soon);
  soon = setTimeout(sync, delay);
}

function hear({ name, data }: StreamEvent, listening: Set<Watch>) {
  if (name === 'ready') {
    failures = 0;
    // A page opened since the connection dropped has missed nothing.
    if (missed) for (const watch of watches) if (covered.has(watch)) watch.heard('stale');
    missed = false;
    lost = undefined;
    covered = listening;
  } else if (name === 'refresh') {
    tell('stale');
  } else if (name === 'change') {
    const { changes } = JSON.parse(data) as { changes: { resource: string; ids: (string | number)[] }[] };
    for (const { resource, ids } of changes) {
      for (const watch of watches) {
        if (watch.resource === resource) watch.heard(ids.map(String));
      }
    }
  }
}

async function listen(mine: AbortController, body: unknown, listening: Set<Watch>) {
  try {
    const response = await openStream(apiPath('realtime'), body, mine.signal);
    const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
    let buffer = '';
    for (;;) {
      const { done, value } = await reader.read();
      if (done || mine !== stream) break;
      const read = readEvents(buffer + value);
      buffer = read.rest;
      for (const event of read.events) {
        // The server ends a stream now and then.
        if (event.name === 'renew') {
          stop();
          return schedule();
        }
        if (event.name === 'replaced') {
          paused = 'replaced';
          return stop();
        }
        hear(event, listening);
      }
    }
  } catch (error) {
    if (mine !== stream) return;
    // Signed out, or not allowed: the page's own requests will say so.
    if (error instanceof ApiError && [401, 403, 404, 422].includes(error.status)) {
      paused = 'refused';
      return stop();
    }
  }
  if (mine !== stream) return;
  stream = undefined;
  lost ??= performance.now();
  missed = true;
  retry = setTimeout(sync, retryDelay(failures++));
}

/** Come back to a tab that had let go of its stream. */
function resume() {
  clearTimeout(hiding);
  if (document.hidden || (paused !== 'hidden' && paused !== 'replaced')) return;
  paused = undefined;
  missed = true;
  sync();
}

function hidden() {
  clearTimeout(hiding);
  const entry = performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined;
  hiding = setTimeout(() => {
    paused = 'hidden';
    stop();
  }, hiddenDelay(entry?.nextHopProtocol ?? ''));
}

document.addEventListener('visibilitychange', () => (document.hidden ? hidden() : resume()));
// A tab opened in the background never becomes hidden.
if (document.hidden) hidden();
addEventListener('focus', resume);
addEventListener('pagehide', stop);
addEventListener('pageshow', (event) => {
  if (!event.persisted) return;
  missed = true;
  sync();
});

/** Hear of changes until the returned function is called. */
export function watch(watched: Watch) {
  watches.add(watched);
  if (paused === 'refused') paused = undefined;
  schedule();
  return () => {
    watches.delete(watched);
    schedule();
  };
}
