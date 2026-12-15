import type { Field } from './api';

type Props = {
  id: string;
  label: string;
  options: Field['options'];
  value: string[];
  onChange: (value: string[]) => void;
};

/** A box per choice, all in sight. What's ticked keeps the choices' order. */
export default function Checkboxes({ id, label, options, value, onChange }: Props) {
  const toggle = (choice: string, on: boolean) =>
    onChange(options.map((o) => o.value).filter((v) => (v === choice ? on : value.includes(v))));

  return (
    <fieldset id={id} aria-label={label} className="flex flex-wrap gap-x-5 gap-y-1 py-1.5 text-sm">
      {options.map((o) => (
        <label key={o.value} className="flex items-center gap-2">
          <input type="checkbox" className="checkbox" checked={value.includes(o.value)} onChange={(e) => toggle(o.value, e.target.checked)} />
          {o.label}
        </label>
      ))}
    </fieldset>
  );
}
