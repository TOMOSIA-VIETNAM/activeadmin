import { t } from '../../lib/i18n';
import { moment } from './times';
import { pill } from '../values/tones';
import type { Show, Shown } from './types';

const chip = 'rounded-full px-2 py-0.5 text-xs font-medium';

export const boolean: Show = ({ value }) => <>{t(value ? 'values.true_label' : 'values.false_label')}</>;

/** Ticked, with the moment it was in the tooltip; not ticked is a plain "No". */
export const stamp: Show = Object.assign(
  ({ value }: Shown) => <span title={moment(String(value))}>{t('values.true_label')}</span>,
  { blank: () => <>{t('values.false_label')}</> },
);

export const select: Show = ({ field, value }) => {
  const at = field.options.findIndex((o) => o.value === value);
  return (
    <span className={`${chip} ring-1 ring-inset ${pill(field, String(value))}`}>
      {field.options[at]?.label ?? String(value)}
    </span>
  );
};

export const multiSelect: Show = ({ field, value }) => {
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
