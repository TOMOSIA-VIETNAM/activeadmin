import { showTime } from '../clock';
import { instantOf } from '../datetime';
import { locale } from '../i18n';
import type { Show } from './types';

/** A date and time as the panel writes it; seconds would only widen a column. */
export const moment = (value: string) =>
  instantOf(value).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

export const datetime: Show = ({ value }) => <>{moment(String(value))}</>;

// Without a time, `new Date` would read it as UTC and may show the day before.
export const date: Show = ({ value }) => <>{new Date(`${value}T00:00:00`).toLocaleDateString(locale())}</>;

export const time: Show = ({ value }) => <span className="tabular-nums">{showTime(String(value), locale())}</span>;
