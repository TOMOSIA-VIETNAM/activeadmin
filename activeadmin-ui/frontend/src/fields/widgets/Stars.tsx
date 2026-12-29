import { type Field } from '../../api/api';
import { locale, t } from '../../lib/i18n';
import type { Take } from '../inputs/types';
import type { Show, Shown } from '../shown/types';

const rating = (field: Field, value: unknown) => ({
  max: field.stars_max ?? 5,
  value: Number(value ?? 0),
});

export function starsText(field: Field, value: unknown) {
  const { max, value: count } = rating(field, value);
  return count === 0
    ? t('stars.unrated')
    : t('stars.rating', { value: count.toLocaleString(locale()), max: max.toLocaleString(locale()) });
}

function Star({ filled }: { filled: boolean }) {
  return <span aria-hidden="true" className={filled ? 'text-amber-700' : 'text-slate-400'}>{filled ? '★' : '☆'}</span>;
}

function StarsValue({ field, value }: Pick<Shown, 'field' | 'value'>) {
  const { max, value: count } = rating(field, value);
  const label = starsText(field, value);
  // Up to ten stars stay on one line: a row that may wrap lets a table squeeze its
  // column to the width of one star. A longer row wraps, but no narrower than ten.
  const layout = max > 10 ? 'min-w-48 flex-wrap' : 'flex-nowrap';
  return (
    <span role="img" aria-label={label} title={label} className={`inline-flex gap-0.5 ${layout}`}>
      {Array.from({ length: max }, (_, index) => <Star key={index} filled={index < Math.floor(count)} />)}
    </span>
  );
}

export const starsValue: Show = Object.assign(
  ({ field, value }: Shown) => <StarsValue field={field} value={value} />,
  { blank: (field: Field) => <StarsValue field={field} value={0} /> },
);

export const starsInput: Take = ({ field, controlId, value, onChange }) => {
  const { max, value: count } = rating(field, value);
  return (
    <fieldset id={controlId ?? field.key} className="flex flex-wrap items-center gap-2">
      <legend className="sr-only">{field.label}</legend>
      <div className="flex flex-wrap gap-0.5">
        {Array.from({ length: max }, (_, index) => {
          const choice = index + 1;
          return (
            <label key={choice} className="cursor-pointer">
              <input
                type="radio"
                name={controlId ?? field.key}
                aria-label={starsText(field, choice)}
                className="peer sr-only"
                checked={choice === count}
                onChange={() => onChange(choice)}
              />
              <span className="inline-flex size-8 items-center justify-center rounded text-2xl peer-focus-visible:outline-2 peer-focus-visible:outline-brand-600">
                <Star filled={choice <= count} />
              </span>
            </label>
          );
        })}
      </div>
      {!field.required && (
        <button type="button" className="btn" disabled={count === 0} onClick={() => onChange(0)}>
          {t('stars.clear')}
        </button>
      )}
      <span className="sr-only" role="status">{starsText(field, value)}</span>
    </fieldset>
  );
};
