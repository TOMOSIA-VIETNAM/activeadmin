import type { FieldBar } from '../../api/api';
import { sliderStep } from '../values/progress';

type Props = {
  id: string;
  label: string;
  bar: FieldBar;
  value: unknown;
  onChange: (value: string) => void;
  /** What the number box is given, such as its placeholder and whether it's disabled. */
  box: React.InputHTMLAttributes<HTMLInputElement>;
};

/** A number box with a slider beside it, so a bar can be dragged to where it should be. */
export default function ProgressInput({ id, label, bar, value, onChange, box }: Props) {
  const text = String(value ?? '');
  const number = Number(text);
  return (
    <div className="flex items-center gap-3">
      <input
        type="range"
        aria-label={label}
        className="w-48 max-w-full accent-brand-600"
        min={0}
        max={bar.full}
        step={sliderStep(bar.full, bar.step)}
        value={text.trim() && Number.isFinite(number) ? number : 0}
        disabled={box.disabled}
        onChange={(e) => onChange(e.target.value)}
      />
      <input {...box} id={id} inputMode="decimal" className="input w-28" value={text} onChange={(e) => onChange(e.target.value)} />
      {bar.suffix && <span className="text-sm text-slate-500">{bar.suffix}</span>}
    </div>
  );
}
