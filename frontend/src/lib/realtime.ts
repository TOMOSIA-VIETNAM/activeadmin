/** Hearing of changes to records, apart from React and the connection. */

/** What a page shows, and so wants to hear about. */
export type Watched = { resource: string; ids: string[] };

export type StreamEvent = { name: string; data: string };

/** What the server takes from one stream. */
const MOST_RESOURCES = 20;
const MOST_RECORDS = 500;

let offered = false;

/** Whether the app declared `realtime`. */
export const setRealtime = (value: boolean) => {
  offered = value;
};
export const realtimeOffered = () => offered;

/** The complete server-sent events in `buffer`, and what's left of it. */
export function readEvents(buffer: string): { events: StreamEvent[]; rest: string } {
  const blocks = buffer.replace(/\r\n/g, '\n').split('\n\n');
  const rest = blocks.pop()!;
  const events = blocks.flatMap((block) => {
    let name = 'message';
    const data: string[] = [];
    for (const line of block.split('\n')) {
      const [field, ...value] = line.split(':');
      const text = value.join(':').replace(/^ /, '');
      if (field === 'event') name = text;
      else if (field === 'data') data.push(text);
    }
    // A block of comments alone only keeps the connection open.
    return data.length ? [{ name, data: data.join('\n') }] : [];
  });
  return { events, rest };
}

/** One entry for each resource, however many parts of the page show it. */
export function watchList(watched: Iterable<Watched>): Watched[] {
  const merged = new Map<string, Set<string>>();
  for (const { resource, ids } of watched) {
    const all = merged.get(resource) ?? new Set<string>();
    for (const id of ids) all.add(id);
    merged.set(resource, all);
  }
  return [...merged]
    .map(([resource, ids]) => ({ resource, ids: [...ids].sort().slice(0, MOST_RECORDS) }))
    .sort((a, b) => a.resource.localeCompare(b.resource))
    .slice(0, MOST_RESOURCES);
}

/** Milliseconds to wait before trying again, after `failures` in a row. */
export const retryDelay = (failures: number, random = Math.random()) =>
  Math.min(30_000, 1000 * 2 ** failures) * (0.5 + random / 2);

/**
 * How long a hidden tab keeps its stream. HTTP/1.1 allows six connections to a
 * host for all the tabs together, so there it lets go soon.
 */
export const hiddenDelay = (protocol: string) => (protocol.startsWith('http/1') ? 5_000 : 60_000);

/**
 * How long ago, in milliseconds, the earliest of what is to be caught up on
 * was asked for, with a little to spare; nothing if there is nothing.
 */
export const ageOf = (now: number, since: number[]) =>
  since.length ? Math.ceil(now - Math.min(...since)) + 500 : undefined;

/**
 * The moments to catch up from: when what no stream has listened for yet was
 * asked for, and when the last stream was lost, if it listened for any of
 * what is watched now. A page opened after that has nothing to make up for it.
 */
export function uncovered<T extends { asOf: number }>(watches: Iterable<T>, covered: Set<T>, lost?: number) {
  const all = [...watches];
  const since = all.filter((watch) => !covered.has(watch)).map((watch) => watch.asOf);
  if (lost !== undefined && all.some((watch) => covered.has(watch))) since.push(lost);
  return since;
}
