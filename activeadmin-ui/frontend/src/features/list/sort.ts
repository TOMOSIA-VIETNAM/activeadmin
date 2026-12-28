// The columns a list is sorted by, first to last, as the address writes them:
// `status,-price`, with `-` before one that descends.

export type Order = { key: string; descending: boolean };

/** `MAX_SORT` in `resource/list/paging.rs`. */
export const MAX_SORT = 3;

/** `dir` is how links from before several columns said the direction. */
export function readOrder(sort: string, dir = ''): Order[] {
  return sort
    .split(',')
    .filter(Boolean)
    .map((part, at) =>
      part.startsWith('-')
        ? { key: part.slice(1), descending: true }
        : { key: part, descending: at === 0 && dir === 'desc' },
    );
}

export const writeOrder = (order: Order[]) => order.map((o) => (o.descending ? `-${o.key}` : o.key)).join(',');

/**
 * The order after a heading is clicked. Alone it sorts by that column, turning
 * it round if it already did. With Shift (`adding`) the column goes after the
 * others, then turns round, then is taken out.
 */
export function clicked(order: Order[], key: string, adding: boolean): Order[] {
  const at = order.findIndex((o) => o.key === key);
  if (!adding) return [{ key, descending: order.length === 1 && at === 0 && !order[0].descending }];
  if (at < 0) return order.length < MAX_SORT ? [...order, { key, descending: false }] : order;
  return order[at].descending
    ? order.filter((o) => o.key !== key)
    : order.map((o) => (o.key === key ? { key, descending: true } : o));
}
