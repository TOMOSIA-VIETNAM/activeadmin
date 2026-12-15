import { showTime } from '../clock';
import { instantOf } from '../datetime';
import { locale } from '../i18n';
import { relativeTime } from '../relative';
import type { Show } from './types';

/** A date and time as the panel writes it; seconds would only widen a column. */
export const moment = (value: string) =>
  instantOf(value).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

export const datetime: Show = ({ field, value, large }) => {
  const exact = moment(String(value));
  if (!field.relative) return <>{exact}</>;
  const ago = relativeTime(instantOf(String(value)), new Date(), locale());
  // The page has room for both; a table only has the tooltip.
  return (
    <time dateTime={instantOf(String(value)).toISOString()} title={exact}>
      {ago}
      {large && <span className="ml-2 text-slate-400">({exact})</span>}
    </time>
  );
};

// Without a time, `new Date` would read it as UTC and may show the day before.
export const date: Show = ({ value }) => <>{new Date(`${value}T00:00:00`).toLocaleDateString(locale())}</>;

export const time: Show = ({ value }) => <span className="tabular-nums">{showTime(String(value), locale())}</span>;
