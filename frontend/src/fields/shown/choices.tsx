import { t } from '../../lib/i18n';
import { moment } from './times';
import { stateClass, stateOf } from '../values/status';
import { pill } from '../values/tones';
import type { State } from '../../api/api';
import type { Show, Shown } from './types';

const chip = 'rounded-full px-2 py-0.5 text-xs font-medium';

export const boolean: Show = Object.assign(
  ({ value }: Shown) => <>{t(value ? 'values.true_label' : 'values.false_label')}</>,
  { blank: (field: Shown['field']) => field.nil_as_indeterminate
    ? <span role="img" aria-label={t('values.indeterminate')} title={t('values.indeterminate')} className="text-slate-500">⊖</span>
    : <span className="text-slate-400">—</span> },
);

/** Ticked, with the moment it was in the tooltip; not ticked is a plain "No". */
export const stamp: Show = Object.assign(
  ({ value }: Shown) => <span title={moment(String(value))}>{t('values.true_label')}</span>,
  { blank: () => <>{t('values.false_label')}</> },
);

export const select: Show = ({ field, value }) => {
  const at = field.options.findIndex((o) => o.value === value);
  return (
    <span className={`${chip} ring-1 ring-inset ${pill(field, String(value))}`}>
      {field.select_display_value ? String(value) : field.options[at]?.label ?? String(value)}
    </span>
  );
};

/** A small mark for a state, different in shape as well as color. */
function StateMark({ state }: { state: State }) {
  const common = { width: 12, height: 12, viewBox: '0 0 16 16', fill: 'none', stroke: 'currentColor', strokeWidth: 2, 'aria-hidden': true };
  switch (state) {
    case 'loading':
      return (
        <svg {...common} className="animate-spin motion-reduce:animate-none">
          <circle cx="8" cy="8" r="6" opacity="0.25" />
          <path d="M14 8a6 6 0 0 0-6-6" strokeLinecap="round" />
        </svg>
      );
    case 'success':
      return (
        <svg {...common}>
          <path d="m3.5 8.5 3 3 6-7" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case 'failed':
      return (
        <svg {...common}>
          <path d="m4 4 8 8m0-8-8 8" strokeLinecap="round" />
        </svg>
      );
    default:
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="2.5" fill="currentColor" stroke="none" />
        </svg>
      );
  }
}

/** The value's name, with the state it stands for beside it. */
export const status: Show = ({ field, value }) => {
  const text = String(value);
  const state = stateOf(field, text);
  return (
    <span
      className={`${chip} inline-flex items-center gap-1.5 ring-1 ring-inset ${stateClass(state)}`}
      title={t(`values.state_${state}`)}
    >
      <StateMark state={state} />
      {field.options.find((o) => o.value === text)?.label ?? text}
    </span>
  );
};

export const multiSelect: Show = ({ field, value }) => {
  if (Array.isArray(value) && value.length === 0 && field.kind === 'boolean_group') {
    return <span className="text-slate-500">{t('form.no_checked_choices')}</span>;
  }
  if (!Array.isArray(value)) return <>{String(value)}</>;
  return (
    <span className={`inline-flex flex-wrap gap-1 ${value.length > 1 ? 'min-w-40' : ''}`}>
      {value.map(String).map((chosen) => (
        <span key={chosen} className={`${chip} ring-1 ring-inset ${pill(field, chosen)}`}>
          {field.options.find((o) => o.value === chosen)?.label ?? chosen}
        </span>
      ))}
    </span>
  );
};

export const tags: Show = ({ value }) => {
  if (!Array.isArray(value)) return <>{String(value)}</>;
  return (
    <span className={`inline-flex flex-wrap gap-1 ${value.length > 1 ? 'min-w-40' : ''}`}>
      {value.map((tag) => (
        <span key={String(tag)} className={`${chip} bg-slate-100 text-slate-700`}>
          {String(tag)}
        </span>
      ))}
    </span>
  );
};
