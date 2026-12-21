import type { FieldBar } from '../../api/api';
import { locale, rtl } from '../../lib/i18n';
import { percent, reached } from '../values/progress';
import { barColor } from '../values/tones';

type Props = {
  bar: FieldBar;
  value: number;
  label: string;
  /** Room for a longer bar, as on the detail page. */
  large?: boolean;
};

/** A number drawn as a bar, with its figure, and marks for the steps along it. */
export default function ProgressBar({ bar, value, label, large }: Props) {
  const here = reached(value, bar.steps);
  return (
    <span className="flex items-center gap-2">
      <span
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={bar.full}
        aria-valuenow={value}
        aria-valuetext={here ? `${value} · ${here.label}` : undefined}
        className={`relative h-2 shrink-0 rounded-full bg-slate-200 ${large ? 'w-48' : 'w-24'}`}
      >
        <span className={`block h-full rounded-full ${barColor(bar.tone)}`} style={{ width: `${percent(value, bar.full)}%` }} />
        {bar.steps?.map((s) => (
          <span
            key={s.at}
            title={`${s.label} · ${s.at.toLocaleString(locale())}`}
            className="absolute -top-0.5 h-3 w-0.5 bg-slate-500/70"
            style={{ insetInlineStart: `${percent(s.at, bar.full)}%`, translate: rtl() ? '50% 0' : '-50% 0' }}
          />
        ))}
      </span>
      <span className="tabular-nums text-xs text-slate-600">
        {value.toLocaleString(locale())}
        {bar.suffix}
        {here && <span className="ms-1.5 text-slate-500">{here.label}</span>}
      </span>
    </span>
  );
}
