import { useState } from 'react';
import { blankPair, fromPairs, type Pair, toPairs } from '../values/keyvalue';
import { t } from '../../lib/i18n';

type Props = {
  id: string;
  value: unknown;
  onChange: (value: Record<string, string> | string[][]) => void;
  /** The only keys there are; the rows can't be added, removed or renamed. */
  fixed?: string[];
  /** What the columns are headed, instead of the usual. */
  keyLabel?: string;
  valueLabel?: string;
  /** What to show in the empty value of a key. */
  hints?: Record<string, string>;
  /** What the buttons say, instead of the usual; `%{key}` is the row's key. */
  addLabel?: string;
  removeLabel?: string;
  disabled?: boolean;
};

/**
 * Rows of a key and a value. Drawn from the value once: afterwards the rows
 * are held here and each change reports what they make.
 */
export default function KeyValueInput({ id, value, onChange, fixed = [], keyLabel, valueLabel, hints = {}, addLabel, removeLabel, disabled }: Props) {
  const keyHead = keyLabel ?? t('form.key_header');
  const valueHead = valueLabel ?? t('form.value_header');
  const removing = (key: string) => (removeLabel ? removeLabel.replace('%{key}', key) : t('form.remove_row', { key }));
  const [rows, setRows] = useState<Pair[]>(() => toPairs(value, fixed));
  const change = (next: Pair[]) => {
    setRows(next);
    onChange(fromPairs(next, fixed));
  };
  const edit = (at: number, part: 'key' | 'value', text: string) =>
    change(rows.map((row, i) => (i === at ? { ...row, [part]: text } : row)));
  // Two rows with one key can't both be kept: the server says so, and so do we.
  const twice = (row: Pair) => row.key.trim() !== '' && rows.some((other) => other.id !== row.id && other.key === row.key);

  return (
    <div id={id} className="space-y-1.5">
      {rows.length > 0 && (
        <div className="grid grid-cols-[minmax(6rem,1fr)_minmax(8rem,2fr)_auto] items-center gap-x-2 gap-y-1.5 text-sm">
          <span className="text-xs font-medium text-slate-500">{keyHead}</span>
          <span className="text-xs font-medium text-slate-500">{valueHead}</span>
          <span />
          {rows.map((row, i) => (
            <div key={row.id} className="contents">
              {fixed.length ? (
                <span className="truncate py-1 text-slate-700">{row.key}</span>
              ) : (
                <input
                  className={`input ${twice(row) ? 'border-red-400' : ''}`}
                  aria-label={keyHead}
                  value={row.key}
                  disabled={disabled}
                  onChange={(e) => edit(i, 'key', e.target.value)}
                />
              )}
              <input
                className="input"
                aria-label={row.key || valueHead}
                value={row.value}
                placeholder={hints[row.key]}
                disabled={disabled}
                onChange={(e) => edit(i, 'value', e.target.value)}
              />
              {fixed.length ? (
                <span />
              ) : (
                <button
                  type="button"
                  className="btn-icon"
                  aria-label={removing(row.key)}
                  title={removing(row.key)}
                  disabled={disabled}
                  onClick={() => change(rows.filter((_, at) => at !== i))}
                >
                  ✕
                </button>
              )}
            </div>
          ))}
        </div>
      )}
      {!fixed.length && (
        <button
          type="button"
          className="btn"
          disabled={disabled}
          onClick={() => change([...rows, blankPair()])}
        >
          {addLabel ?? t('form.add_row')}
        </button>
      )}
    </div>
  );
}
