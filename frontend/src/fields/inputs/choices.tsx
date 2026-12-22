import ChoiceChecklist from '../widgets/ChoiceChecklist';
import { enabledKeys } from '../values/booleanGroup';
import Checkboxes from '../widgets/Checkboxes';
import { t } from '../../lib/i18n';
import OptionSelect from '../widgets/OptionSelect';
import RadioGroup from '../widgets/RadioGroup';
import TagsInput from '../widgets/TagsInput';
import { boxOf, type Take } from './types';

export const boolean: Take = ({ field, controlId, value, onChange }) => (
  <input
    id={controlId ?? field.key}
    name={field.key}
    type="checkbox"
    role={field.toggle ? 'switch' : undefined}
    className={field.toggle ? 'switch' : 'checkbox'}
    checked={value === true}
    onChange={(e) => onChange(e.target.checked)}
  />
);

/** Ticked while there is a time; the server keeps it, or writes now. */
export const stamp: Take = ({ field, controlId, value, onChange }) => (
  <input
    id={controlId ?? field.key}
    name={field.key}
    type="checkbox"
    className="checkbox"
    checked={!!value}
    onChange={(e) => onChange(e.target.checked)}
  />
);

export const select: Take = ({ field, controlId, value, onChange }) => {
  const text = String(value ?? '');
  if (field.radio) {
    const blank = field.select_blank ?? !field.required;
    return <RadioGroup label={field.label} value={text} onChange={onChange} options={field.options}
      none={blank ? field.select_blank_label ?? field.placeholder ?? t('form.no_choice') : undefined} />;
  }
  return <OptionSelect {...boxOf(field, controlId)} value={text} onChange={onChange} options={field.options}
    allowBlank={field.select_blank} none={field.select_blank_label ?? field.placeholder ?? t('form.choose')} />;
};

export const country: Take = ({ field, controlId, value, onChange }) => (
  <OptionSelect
    {...boxOf(field, controlId)}
    label={field.label}
    value={String(value ?? '').toUpperCase()}
    onChange={onChange}
    options={field.options}
    none={t('form.choose_country')}
    allowBlank={field.country?.include_blank ?? !field.required}
    matchCode
  />
);

export const multiSelect: Take = ({ field, controlId, value, onChange }) => (
  <Checkboxes id={controlId ?? field.key} label={field.label} options={field.options} value={Array.isArray(value) ? value.map(String) : []} onChange={onChange} />
);

export const booleanGroup: Take = ({ field, controlId, value, onChange }) => (
  <Checkboxes
    id={controlId ?? field.key}
    label={field.label}
    options={field.options}
    value={enabledKeys(field, value)}
    onChange={(checked) => onChange(Object.fromEntries(field.options.map(({ value }) => [value, checked.includes(value)])))}
  />
);

export const checkboxList: Take = ({ field, controlId, value, onChange }) => (
  <ChoiceChecklist field={field} controlId={controlId} value={Array.isArray(value) ? value.map(String) : []} onChange={onChange} />
);

export const tags: Take = ({ field, controlId, value, onChange }) => (
  <TagsInput
    id={controlId ?? field.key}
    value={Array.isArray(value) ? value.map(String) : []}
    onChange={onChange}
    suggestions={field.suggestions ?? []}
    only={field.only_suggestions}
  />
);
