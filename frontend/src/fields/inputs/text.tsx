import { lazy, Suspense } from 'react';
import { inputTime } from '../values/clock';
import { fromInput, toInput, zone } from '../../lib/datetime';
import { t } from '../../lib/i18n';
import { currencyOf, placesOf } from '../values/money';
import ColorInput from '../widgets/ColorInput';
import MoneyInput from '../widgets/MoneyInput';
import PasswordInput from '../widgets/PasswordInput';
import ProgressInput from '../widgets/ProgressInput';
import { RangeInput, SliderInput } from '../widgets/SliderInput';
import { boxOf, type Take } from './types';

// The editors are bigger than the rest of the panel: fetch them only when needed.
const RichEditor = lazy(() => import('../widgets/RichEditor'));
const CodeEditor = lazy(() => import('../widgets/CodeEditor'));
const MarkdownEditor = lazy(() => import('../widgets/MarkdownEditor'));

const loading = <p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>;
const textOf = (value: unknown) => String(value ?? '');

/** A line of text, which is what a kind without an input of its own gets. */
export const text: Take = ({ field, controlId, value, onChange }) => (
  <input {...boxOf(field, controlId)} inputMode="text" value={textOf(value)} onChange={(e) => onChange(e.target.value)} />
);

/** An `<input>` of the browser's own type for the kind: `date`, `email`. */
export const typed: Take = ({ field, controlId, value, onChange }) => (
  <input {...boxOf(field, controlId)} type={field.kind} value={textOf(value)} onChange={(e) => onChange(e.target.value)} />
);

export const textarea: Take = ({ field, controlId, value, onChange }) => (
  <textarea {...boxOf(field, controlId)} rows={field.rows ?? 5} value={textOf(value)} onChange={(e) => onChange(e.target.value)} />
);

export const color: Take = ({ field, controlId, value, onChange }) => (
  <ColorInput id={controlId ?? field.key} value={value} onChange={onChange} placeholder={boxOf(field, controlId).placeholder} disabled={field.readonly} />
);

export const json: Take = ({ field, controlId, value, onChange }) => (
  <textarea {...boxOf(field, controlId)} className="input font-mono" rows={8} spellCheck={false} value={textOf(value)} onChange={(e) => onChange(e.target.value)} />
);

export const password: Take = ({ field, controlId, value, onChange }) => (
  <PasswordInput {...boxOf(field, controlId)} revealable={field.revealable} value={textOf(value)} onChange={(e) => onChange(e.target.value)} />
);

export const range: Take = ({ field, controlId, value, onChange }) => (
  <RangeInput id={controlId ?? field.key} label={field.label} slider={field.slider!} value={value} onChange={onChange} box={boxOf(field, controlId)} />
);

export const number: Take = ({ field, controlId, value, onChange }) =>
  field.slider ? (
    <SliderInput id={controlId ?? field.key} label={field.label} slider={field.slider} value={value} onChange={onChange} box={boxOf(field, controlId)} />
  ) : field.bar ? (
    <ProgressInput id={controlId ?? field.key} label={field.label} bar={field.bar} value={value} onChange={onChange} box={boxOf(field, controlId)} />
  ) : (
    <input {...boxOf(field, controlId)} inputMode="decimal" value={textOf(value)} onChange={(e) => onChange(e.target.value)} />
  );

export const money: Take = ({ field, controlId, value, onChange, record }) => {
  const currency = currencyOf(field, record);
  return (
    <MoneyInput
      id={controlId ?? field.key}
      className="input"
      placeholder={boxOf(field, controlId).placeholder}
      value={value}
      onChange={onChange}
      currency={currency}
      places={currency ? placesOf(field, currency) : 0}
    />
  );
};

export const datetime: Take = ({ field, controlId, value, onChange }) => {
  const local = textOf(value) ? toInput(textOf(value)) : '';
  return (
    <span className="flex items-center gap-2">
      <input {...boxOf(field, controlId)} type="datetime-local" step={local.length > 16 ? 1 : undefined} value={local} onChange={(e) => onChange(e.target.value ? fromInput(e.target.value) : '')} />
      <span className="whitespace-nowrap text-xs text-slate-500">{zone()}</span>
    </span>
  );
};

export const time: Take = ({ field, controlId, value, onChange }) => {
  const clock = inputTime(textOf(value));
  // Seconds are only asked about when there are some to keep.
  return <input {...boxOf(field, controlId)} type="time" step={clock.length > 5 ? 1 : undefined} value={clock} onChange={(e) => onChange(e.target.value)} />;
};

export const richText: Take = ({ field, controlId, value, onChange, uploadUrl, onBusy, onError }) => (
  <Suspense fallback={loading}>
    <RichEditor
      id={controlId ?? field.key}
      value={textOf(value)}
      onChange={onChange}
      uploadUrl={field.pictures ? uploadUrl : undefined}
      onBusy={onBusy}
      onError={onError}
    />
  </Suspense>
);

export const markdown: Take = ({ field, controlId, value, onChange }) => (
  <Suspense fallback={loading}>
    <MarkdownEditor id={controlId ?? field.key} label={field.label} value={textOf(value)} onChange={onChange} rows={field.rows ?? 8} />
  </Suspense>
);

export const code: Take = ({ field, controlId, value, onChange }) => (
  <Suspense fallback={loading}>
    <CodeEditor id={controlId ?? field.key} label={field.label} value={textOf(value)} onChange={onChange} language={field.language} rows={field.rows ?? 8} />
  </Suspense>
);
