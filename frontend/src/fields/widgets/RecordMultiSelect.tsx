import { nameOf, useChoices } from '../values/choices';
import MultiSelect from './MultiSelect';
import RecordSelect from './RecordSelect';

type Props = {
  id: string;
  /** Where the choices come from. */
  url: string;
  /** The ids picked, separated by commas. */
  value: string;
  onChange: (value: string) => void;
  none: string;
  label: string;
  onError: (e: unknown) => void;
};

/**
 * Picks any number of records, ticked from a list, with its label beside it.
 * Where there are too many to list, it is one record picked by typing: a
 * single id is a valid answer too.
 */
export default function RecordMultiSelect({ id, url, value, onChange, none, label, onError }: Props) {
  const { first, searchable } = useChoices(url, onError);
  if (searchable) {
    return (
      <div className="flex items-center gap-2 text-sm text-slate-500">
        <span aria-hidden>{label}</span>
        <RecordSelect id={id} url={url} value={value} onChange={onChange} none={none} className="input w-auto" label={label} onError={onError} />
      </div>
    );
  }
  const options = (first ?? []).map((c) => ({ value: String(c.id), label: nameOf(c) }));
  return <MultiSelect id={id} label={label} options={options} value={value} onChange={onChange} />;
}
