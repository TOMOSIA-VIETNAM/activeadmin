import type { FieldSlider } from '../../api/api';
import { t } from '../../lib/i18n';
import { endsOf, moved } from '../values/slider';

type Common = {
  id: string;
  label: string;
  slider: FieldSlider;
  /** What the number boxes are given, such as their placeholder and whether they're disabled. */
  box: React.InputHTMLAttributes<HTMLInputElement>;
};

/** A number box with a slider beside it. */
export function SliderInput({ id, label, slider, value, onChange, box }: Common & { value: unknown; onChange: (value: string) => void }) {
  const text = String(value ?? '');
  const number = Number(text);
  return (
    <div className="flex items-center gap-3">
      <input
        type="range"
        aria-label={label}
        className="w-48 max-w-full accent-brand-600"
        min={slider.min}
        max={slider.max}
        step={slider.step ?? 'any'}
        value={text.trim() && Number.isFinite(number) ? number : slider.min}
        disabled={box.disabled}
        onChange={(e) => onChange(e.target.value)}
      />
      <input {...box} id={id} inputMode="decimal" className="input w-28" value={text} onChange={(e) => onChange(e.target.value)} />
    </div>
  );
}

/** Two sliders, a low end and a high end, that can't pass each other. */
export function RangeInput({ id, label, slider, value, onChange, box }: Common & { value: unknown; onChange: (value: number[]) => void }) {
  const ends = endsOf(value, slider);
  const handles = [
    { handle: 'low' as const, name: t('slider.low'), at: ends[0] },
    { handle: 'high' as const, name: t('slider.high'), at: ends[1] },
  ];
  return (
    <div className="space-y-1.5">
      {handles.map(({ handle, name, at }) => (
        <div key={handle} className="flex items-center gap-3">
          <span className="w-12 text-xs text-slate-500">{name}</span>
          <input
            type="range"
            aria-label={`${label}: ${name}`}
            className="w-48 max-w-full accent-brand-600"
            min={slider.min}
            max={slider.max}
            step={slider.step ?? 'any'}
            value={at}
            disabled={box.disabled}
            onChange={(e) => onChange(moved(ends, handle, Number(e.target.value)))}
          />
          <input
            {...box}
            id={handle === 'low' ? id : undefined}
            inputMode="decimal"
            aria-label={`${label}: ${name}`}
            className="input w-28"
            value={at}
            onChange={(e) => e.target.value.trim() !== '' && Number.isFinite(Number(e.target.value)) && onChange(moved(ends, handle, Number(e.target.value)))}
          />
        </div>
      ))}
    </div>
  );
}
