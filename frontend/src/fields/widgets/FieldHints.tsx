import { useId } from 'react';
import type { Field } from '../../api/api';
import Icon from '../../components/Icon';
import Tip from '../../components/Tip';
import { locale, t } from '../../lib/i18n';

export function LabelTip({ field, withHelp }: { field: Field; withHelp?: boolean }) {
  const id = useId();
  const text = [field.tooltip, withHelp && field.label_help].filter(Boolean).join(' ');
  if (!text) return null;
  return (
    <Tip text={text} className="ml-1 inline-flex align-middle" openOnClick>
      <button
        type="button"
        aria-label={t('form.field_tip', { field: field.label })}
        aria-describedby={id}
        className="cursor-pointer rounded text-slate-500 hover:text-brand-700"
      >
        <Icon name="info" />
      </button>
      <span id={id} className="sr-only">{text}</span>
    </Tip>
  );
}

export function LabelHelp({ field }: { field: Field }) {
  return field.label_help && (
    <span className="block max-w-64 whitespace-normal break-words text-xs font-normal text-slate-500">{field.label_help}</span>
  );
}

export function FieldCaption({ field, htmlFor, required, showHelp = true }: {
  field: Field;
  htmlFor?: string;
  required?: boolean;
  showHelp?: boolean;
}) {
  const label = <>{field.label}{required && <span className="text-red-500"> *</span>}</>;
  return (
    <>
      {htmlFor ? <label htmlFor={htmlFor}>{label}</label> : label}
      <LabelTip field={field} />
      {showHelp && <LabelHelp field={field} />}
    </>
  );
}

export function FieldHelp({ field }: { field: Field }) {
  if (field.help_html) {
    return <div className="rich-text mt-1 text-sm text-slate-500" dangerouslySetInnerHTML={{ __html: field.help_html }} />;
  }
  return field.help && <p className="mt-1 text-sm text-slate-500">{field.help}</p>;
}

export function NullValueHelp({ field }: { field: Field }) {
  if (!field.null_values) return null;
  const markers = field.null_values.filter((value) => value.trim() !== '');
  const text = markers.length
    ? t('form.null_values_help', { values: new Intl.ListFormat(locale()).format(markers.map((value) => JSON.stringify(value))) })
    : t('form.null_value_help');
  return <p className={markers.length ? 'mt-1 text-sm text-slate-500' : 'sr-only'}>{text}</p>;
}
