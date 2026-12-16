// How long a notice stays, as the server says.

let timeout: number | null = null;

/** Set when the panel's description arrives. `null` keeps a notice until the user leaves the page. */
export const setNoticeTimeout = (ms: number | null) => {
  timeout = ms;
};

export const noticeTimeout = () => timeout;
