import { useState } from 'react';
import Combobox, { type Option } from './Combobox';
import { inGroups } from '../values/groups';

/** Above this many, the list is searched rather than scrolled. */
const SCROLLABLE = 15;

type Props = {
  id: string;
  value: string;
  onChange: (value: string) => void;
  options: Option[];
  /** What choosing nothing is called. */
  none: string;
  className: string;
  label?: string;
  allowBlank?: boolean;
  matchCode?: boolean;
};

/** Picks one of a fixed list: a plain dropdown while it's short. */
export default function OptionSelect(props: Props) {
  const { id, value, onChange, options, none, className, label, allowBlank = true, matchCode } = props;
  const [text, setText] = useState('');

  if (options.length <= SCROLLABLE) {
    return (
      <select
        id={id}
        name={id}
        aria-label={label}
        className={className}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        <option value="" disabled={!allowBlank}>{none}</option>
        {inGroups(options).map((run) =>
          run.group === undefined ? (
            run.options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)
          ) : (
            <optgroup key={run.group} label={run.group}>
              {run.options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
            </optgroup>
          ),
        )}
      </select>
    );
  }

  const typed = text.toLowerCase();
  // In the order the app declared them, which may mean something.
  const matches = options.filter((o) => o.label.toLowerCase().includes(typed) || (matchCode && o.value.toLowerCase().includes(typed)));
  const chosen = options.find((o) => o.value === value)?.label ?? value;
  return <Combobox {...props} shown={chosen} text={text} onText={setText} matches={matches} />;
}
