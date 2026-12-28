import { locale } from '../../lib/i18n';
import { isBig, showNumber } from '../../lib/numbers';
import { rangeText } from '../values/slider';
import { currencyOf, placesOf, showMoney } from '../values/money';
import ProgressBar from '../widgets/ProgressBar';
import { href } from '../../app/route';
import type { Show } from './types';

const figure = (value: unknown) => <span className="tabular-nums">{showNumber(value, locale())}</span>;

export const number: Show = ({ field, value, large }) =>
  field.bar && !isBig(value) ? <ProgressBar bar={field.bar} value={Number(value)} label={field.label} large={large} /> : figure(value);

export const range: Show = ({ value }) => <span className="tabular-nums">{rangeText(value)}</span>;

export const money: Show = ({ field, row, value }) => {
  const currency = currencyOf(field, row);
  if (!currency) return undefined;
  return <span className="tabular-nums">{showMoney(value as number | string, currency, placesOf(field, currency), locale())}</span>;
};

export const aggregate: Show = ({ field, row, value, recordUrl, interactive }) => {
  const { tally } = field;
  if (!tally?.to || !interactive) return figure(value);
  const to =
    tally.to === 'list'
      ? `${href(tally.resource)}?${new URLSearchParams({ [`f.${tally.key}`]: String(row.id), scope: '', defaults: '0' })}`
      : // The record's own page lists what was counted.
        href(`${recordUrl.split('/').slice(-2).join('/')}`);
  return (
    <a href={to} className="text-brand-600 hover:underline">
      {figure(value)}
    </a>
  );
};
