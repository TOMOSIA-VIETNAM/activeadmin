import Checkboxes from '../Checkboxes';
import { t } from '../i18n';
import OptionSelect from '../OptionSelect';
import RadioGroup from '../RadioGroup';
import TagsInput from '../TagsInput';
import { boxOf, type Take } from './types';

export const boolean: Take = ({ field, value, onChange }) => (
  <input
    id={field.key}
    name={field.key}
    type="checkbox"
    role={field.toggle ? 'switch' : undefined}
    className={field.toggle ? 'switch' : 'checkbox'}
    checked={value === true}
    onChange={(e) => onChange(e.target.checked)}
  />
);

/** Ticked while there is a time; the server keeps it, or writes now. */
export const stamp: Take = ({ field, value, onChange }) => (
  <input
    id={field.key}
    name={field.key}
    type="checkbox"
    className="checkbox"
    checked={!!value}
    onChange={(e) => onChange(e.target.checked)}
  />
);

export const select: Take = ({ field, value, onChange }) => {
  const text = String(value ?? '');
  if (field.radio) {
    return <RadioGroup label={field.label} value={text} onChange={onChange} options={field.options} none={field.required ? undefined : t('form.no_choice')} />;
  }
  return <OptionSelect {...boxOf(field)} value={text} onChange={onChange} options={field.options} none={t('form.choose')} />;
};

export const multiSelect: Take = ({ field, value, onChange }) => (
  <Checkboxes id={field.key} label={field.label} options={field.options} value={Array.isArray(value) ? value.map(String) : []} onChange={onChange} />
);

export const tags: Take = ({ field, value, onChange }) => (
  <TagsInput
    id={field.key}
    value={Array.isArray(value) ? value.map(String) : []}
    onChange={onChange}
    suggestions={field.suggestions ?? []}
    only={field.only_suggestions}
  />
);
