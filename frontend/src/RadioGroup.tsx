import { useId } from 'react';
import { type Option } from './Combobox';

type Props = {
  id: string;
  label: string;
  value: string;
  onChange: (value: string) => void;
  options: Option[];
  /** What choosing nothing is called, when that's allowed. */
  none?: string;
};

/** Picks one of a fixed list, with every choice in sight. */
export default function RadioGroup({ id, label, value, onChange, options, none }: Props) {
  // Two records' groups can be on screen at once, and mustn't share a choice.
  const name = useId();
  const all = none ? [{ value: '', label: none }, ...options] : options;
  return (
    <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-x-4 gap-y-1 py-1.5">
      {all.map((o, i) => (
        <label key={o.value} className="flex cursor-pointer items-center gap-2 text-sm">
          <input
            // The field's own label points here.
            id={i === 0 ? id : undefined}
            type="radio"
            name={name}
            className="size-4 cursor-pointer accent-brand-600"
            checked={value === o.value}
            onChange={() => onChange(o.value)}
          />
          {o.label}
        </label>
      ))}
    </div>
  );
}
