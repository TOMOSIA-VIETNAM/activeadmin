import { useEffect, useRef, useState } from 'react';
import { t } from '../../lib/i18n';
import { toMajor, toUnits } from '../values/money';

type Props = {
  id?: string;
  className: string;
  /** Units, or what was typed when it isn't an amount. */
  value: unknown;
  onChange: (value: unknown) => void;
  /** `undefined` while the record hasn't chosen a currency. */
  currency?: string;
  places: number;
  label?: string;
  placeholder?: string;
};

const written = (value: unknown, places: number) =>
  typeof value === 'number' ? toMajor(value, places) : /^-?\d+$/.test(String(value ?? '')) ? toMajor(Number(value), places) : String(value ?? '');

/** An amount typed with a decimal point, handed on in the currency's smallest unit. */
export default function MoneyInput({ value, onChange, currency, places, className, label, placeholder, id }: Props) {
  const [text, setText] = useState(() => written(value, places));
  // What was handed on last, to tell it from a value set elsewhere.
  const sent = useRef(value);
  const shownPlaces = useRef(places);

  const send = (typed: string) => {
    // What isn't an amount goes as typed, for the server to refuse.
    const next = typed.trim() === '' ? '' : String(toUnits(typed, places) ?? typed);
    sent.current = next;
    onChange(next);
  };

  useEffect(() => {
    if (value !== sent.current) {
      sent.current = value;
      setText(written(value, places));
    }
  }, [value]);

  // Another currency: what's typed stays, and is read its way.
  useEffect(() => {
    if (places === shownPlaces.current) return;
    shownPlaces.current = places;
    if (text) send(text);
  }, [places]);

  return (
    <span className="flex items-center gap-2">
      <input
        id={id}
        name={id}
        className={className}
        inputMode="decimal"
        aria-label={label}
        placeholder={currency ? placeholder : t('form.currency_first')}
        disabled={!currency}
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          send(e.target.value);
        }}
      />
      {currency && <span className="text-sm text-slate-500">{currency}</span>}
    </span>
  );
}
