/** What the browser tab says: the page, then the app, as in `Mouse #3 — Admin`. */
export const windowTitle = (page: string | undefined, app: string) => (page && page !== app ? `${page} — ${app}` : app);
