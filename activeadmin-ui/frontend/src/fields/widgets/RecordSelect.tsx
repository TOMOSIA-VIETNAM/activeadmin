import { useState } from 'react';
import { type Choice } from '../../api/api';
import { nameOf, useChoices, useMatches, useNamed } from '../values/choices';
import Combobox from './Combobox';

type Props = {
  id?: string;
  /** Where the choices come from. */
  url: string;
  value: string;
  onChange: (value: string) => void;
  /** What choosing nothing is called. */
  none: string;
  className: string;
  label?: string;
  alwaysSearch?: boolean;
  onError: (e: unknown) => void;
};

/**
 * Picks one record: a plain dropdown while they all fit in one, else a box to
 * type in.
 */
export default function RecordSelect(props: Props) {
  const { id, url, value, onChange, none, className, label, onError } = props;
  const { first, searchable: many } = useChoices(url, onError);
  const searchable = first && (props.alwaysSearch || many);
  // The saved value may be one that's no longer offered: name it all the same.
  const outside = first && value && !first.some((c) => String(c.id) === value) ? [value] : [];
  const name = useNamed(url, searchable ? [] : outside, first ?? [], onError);
  if (searchable) return <Search {...props} first={first!} />;
  return (
    <select
      id={id}
      name={id}
      aria-label={label}
      className={className}
      disabled={!first}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      <option value="">{none}</option>
      {/* Keep the saved value selectable even if it isn't in the list. */}
      {value && !first?.some((c) => String(c.id) === value) && <option value={value}>{name(value)}</option>}
      {/* An option takes no padding, but it keeps these spaces. */}
      {first?.map((c) => (
        <option key={c.id} value={c.id}>{'\u00a0\u00a0\u00a0'.repeat(c.depth ?? 0) + nameOf(c)}</option>
      ))}
    </select>
  );
}

function Search({ id, url, value, onChange, none, className, label, onError, first }: Props & { first: Choice[] }) {
  const [text, setText] = useState('');
  const matches = useMatches(url, text, onError);
  const [picked, setPicked] = useState<Choice[]>([]);
  const name = useNamed(url, value ? [value] : [], [...picked, ...first], onError);

  return (
    <Combobox
      id={id ?? url}
      label={label}
      className={className}
      none={none}
      value={value}
      shown={value ? name(value) : ''}
      onChange={(chosen) => {
        // Keep its name, which a later search may not return.
        const choice = matches?.find((c) => String(c.id) === chosen);
        if (choice) setPicked([choice]);
        onChange(chosen);
      }}
      text={text}
      onText={setText}
      matches={matches?.map((c) => ({ value: String(c.id), label: nameOf(c), depth: c.depth }))}
    />
  );
}
