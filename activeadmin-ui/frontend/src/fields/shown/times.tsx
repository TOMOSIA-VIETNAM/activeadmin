import { showTime } from '../values/clock';
import { dayText, instantOf, momentText } from '../../lib/datetime';
import { locale } from '../../lib/i18n';
import { relativeTime } from '../../lib/relative';
import type { Show } from './types';

/** A date and time as the panel writes it; seconds would only widen a column. */
export const moment = (value: string) => momentText(value, locale());

export const datetime: Show = ({ field, value, large }) => {
  const exact = moment(String(value));
  if (!field.relative) return <>{exact}</>;
  const ago = relativeTime(instantOf(String(value)), new Date(), locale());
  // The page has room for both; a table only has the tooltip.
  return (
    <time dateTime={instantOf(String(value)).toISOString()} title={exact}>
      {ago}
      {large && <span className="ms-2 text-slate-400">({exact})</span>}
    </time>
  );
};

export const date: Show = ({ field, value }) => <>{dayText(String(value), locale(), field.date_format)}</>;

export const time: Show = ({ value }) => <span className="tabular-nums">{showTime(String(value), locale())}</span>;
