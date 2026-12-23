import { useState } from 'react';
import type { Choice } from '../../api/api';
import { nameOf, useChoices, useMatches, useNamed } from '../values/choices';
import MultiSelect from './MultiSelect';
import { listedId, unlistedId } from '../../lib/ids.ts';

type Props = {
  id: string;
  /** Where the choices come from. */
  url: string;
  /** The ids picked, separated by commas. */
  value: string;
  onChange: (value: string) => void;
  label: string;
  onError: (e: unknown) => void;
};

// Values are written as the comma-separated pick holds them.
const optionOf = (choice: Choice) => ({ value: listedId(choice.id), label: nameOf(choice) });

/**
 * Picks any number of records, ticked from a list. Where there are too many to
 * list, the list is searched.
 */
export default function RecordMultiSelect(props: Props) {
  const { id, url, value, onChange, label, onError } = props;
  const { first, searchable } = useChoices(url, onError);
  const offered = (first ?? []).map(optionOf);
  // One picked but not offered, such as from an old address, stays listed, so
  // ticking another doesn't drop it unseen.
  const outside = first && !searchable && value
    ? value.split(',').filter((one) => !offered.some((o) => o.value === one))
    : [];
  const name = useNamed(url, outside.map(unlistedId), first ?? [], onError);
  if (searchable) return <Searched {...props} first={first!} />;
  const options = [...outside.map((one) => ({ value: one, label: name(unlistedId(one)) })), ...offered];
  return <MultiSelect id={id} label={label} options={options} value={value} onChange={onChange} />;
}

function Searched({ id, url, value, onChange, label, onError, first }: Props & { first: Choice[] }) {
  const [text, setText] = useState('');
  const matches = useMatches(url, text, onError);
  const picked = value ? value.split(',') : [];
  const name = useNamed(url, picked.map(unlistedId), [...first, ...(matches ?? [])], onError);
  // What's ticked stays listed, whatever is searched for.
  const options = [
    ...picked.map((one) => ({ value: one, label: name(unlistedId(one)) })),
    ...(matches ?? first).map(optionOf).filter((o) => !picked.includes(o.value)),
  ];
  return (
    <MultiSelect
      id={id}
      label={label}
      options={options}
      value={value}
      onChange={onChange}
      search={{ text, onText: setText, none: matches?.length === 0 }}
    />
  );
}
