import { hexOf } from '../values/color';
import { t } from '../../lib/i18n';

type Props = {
  id: string;
  value: unknown;
  onChange: (value: string) => void;
  placeholder?: string;
  disabled?: boolean;
};

/** A color: a box to pick it from, and its hex to read or type. */
export default function ColorInput({ id, value, onChange, placeholder, disabled }: Props) {
  const text = typeof value === 'string' ? value : '';
  return (
    <span className="flex items-center gap-2">
      <input
        type="color"
        className={`h-9 w-12 shrink-0 cursor-pointer rounded-md border border-slate-300 bg-white p-1 disabled:cursor-default disabled:opacity-40 ${text ? '' : 'opacity-60'}`}
        aria-label={t('form.pick_color')}
        // A color box can't be empty: while none is chosen it shows the hint's color, dimmed.
        value={hexOf(text) ?? hexOf(placeholder ?? '#3b82f6') ?? '#000000'}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
      />
      <input
        id={id}
        name={id}
        className="input w-32 font-mono"
        spellCheck={false}
        placeholder={placeholder ?? '#3b82f6'}
        value={text}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
      />
    </span>
  );
}
