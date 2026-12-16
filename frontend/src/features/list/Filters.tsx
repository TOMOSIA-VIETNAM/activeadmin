import { Fragment, useEffect, useMemo, useState } from 'react';
import { type CustomFilter, endpoint, type Field, type Resource } from '../../api/api';
import { isShown, waitsOf } from './filtering';
import { type Option } from '../../fields/widgets/Combobox';
import { t } from '../../lib/i18n';
import { placesOf } from '../../fields/values/money';
import MoneyInput from '../../fields/widgets/MoneyInput';
import MultiSelect from '../../fields/widgets/MultiSelect';
import OptionSelect from '../../fields/widgets/OptionSelect';
import RecordMultiSelect from '../../fields/widgets/RecordMultiSelect';
import RecordSelect from '../../fields/widgets/RecordSelect';


type Props = {
  resource: Resource;
  fields: Field[];
  values: Record<string, string>;
  onChange: (key: string, value: string) => void;
  onError: (e: unknown) => void;
};

type FilterProps = Pick<Props, 'resource' | 'onError'> & {
  field: Field;
  value: string;
  onChange: (value: string) => void;
};

/** Kinds narrowed by a "from" and a "to" rather than one choice. */
const isRange = (field: Field) => ['number', 'money', 'date', 'time', 'datetime'].includes(field.kind);

/** The two ends; their values are kept as `price.from` and `price.to`. */
function Range({ field, values, onChange }: { field: Field } & Pick<Props, 'values' | 'onChange'>) {
  const number = field.kind === 'number';
  // A timestamp is narrowed by whole days.
  const type = number ? 'number' : field.kind === 'time' ? 'time' : 'date';
  return (
    <fieldset className="flex min-w-0 max-w-full flex-wrap items-center gap-2 text-sm text-slate-500">
      <legend className="sm:float-left sm:mr-2">{field.label}</legend>
      {(['from', 'to'] as const).map((end) => (
        <Fragment key={end}>
          {end === 'to' && <span aria-hidden>–</span>}
          {field.currency ? (
            <MoneyInput
              className="input w-28"
              label={`${field.label} ${t(`list.${end}`)}`}
              placeholder={t(`list.${end}`)}
              value={values[`${field.key}.${end}`] ?? ''}
              onChange={(value) => onChange(`${field.key}.${end}`, String(value))}
              currency={field.currency}
              places={placesOf(field, field.currency)}
            />
          ) : (
            <input
              type={type}
              step={number ? 'any' : undefined}
              className={`input ${number ? 'w-28' : 'w-auto'}`}
              aria-label={`${field.label} ${t(`list.${end}`)}`}
              placeholder={t(`list.${end}`)}
              title={t(`list.${end}`)}
              value={values[`${field.key}.${end}`] ?? ''}
              onChange={(e) => onChange(`${field.key}.${end}`, e.target.value)}
            />
          )}
        </Fragment>
      ))}
    </fieldset>
  );
}

function Filter({ resource, field, value, onChange, onError }: FilterProps) {
  if (field.kind === 'belongs_to') {
    const url = `${endpoint(resource)}/options/${field.key}?any=1`;
    if (field.filter_many) {
      return <RecordMultiSelect id={`filter-${field.key}`} url={url} value={value} onChange={onChange} none={t('list.all')} label={field.label} onError={onError} />;
    }
    return (
      <div className="flex items-center gap-2 text-sm text-slate-500">
        <span aria-hidden>{field.label}</span>
        <RecordSelect url={url} value={value} onChange={onChange} none={t('list.all')} className="input w-auto" label={field.label} onError={onError} />
      </div>
    );
  }

  // Without a fixed list to pick from, a tag is typed, the whole of it.
  if (['text', 'textarea', 'email'].includes(field.kind) || (field.kind === 'tags' && !field.only_suggestions)) {
    return <TextFilter label={field.label} value={value} onChange={onChange} />;
  }

  // What each filterable kind offers. The server side is `resource/list/filter.rs`.
  const options: Option[] =
    field.kind === 'boolean' || field.kind === 'stamp'
      ? [
          { value: 'true', label: t('values.true_label') },
          { value: 'false', label: t('values.false_label') },
        ]
      : field.kind === 'tags'
        ? (field.suggestions ?? []).map((tag) => ({ value: tag, label: tag }))
        : field.options;

  if (field.filter_many) {
    return <MultiSelect id={`filter-${field.key}`} label={field.label} options={options} value={value} onChange={onChange} />;
  }

  return <Dropdown id={field.key} label={field.label} options={options} value={value} onChange={onChange} />;
}

type DropdownProps = {
  id: string;
  label: string;
  options: Option[];
  value: string;
  onChange: (value: string) => void;
};

function Dropdown({ id, label, ...props }: DropdownProps) {
  // Not a `<label>`: a click on a listed option would go on to reopen the list.
  return (
    <div className="flex items-center gap-2 text-sm text-slate-500">
      <span aria-hidden>{label}</span>
      <OptionSelect {...props} id={`filter-${id}`} label={label} none={t('list.all')} className="input w-auto" />
    </div>
  );
}

/** A typed filter, applied after a pause in typing. */
function TextFilter({ label, value, onChange }: Omit<DropdownProps, 'id' | 'options'>) {
  const [text, setText] = useState(value);
  // Cleared from outside: empty the box too.
  useEffect(() => setText(value), [value]);

  useEffect(() => {
    if (text === value) return;
    const timer = setTimeout(() => onChange(text), 300);
    return () => clearTimeout(timer);
  }, [text]);

  return (
    <label className="flex items-center gap-2 text-sm text-slate-500">
      {label}
      <input className="input w-40" type="search" value={text} onChange={(e) => setText(e.target.value)} />
    </label>
  );
}

function Custom({ filter, value, onChange }: { filter: CustomFilter } & Pick<DropdownProps, 'value' | 'onChange'>) {
  if (filter.choices && filter.many) {
    return <MultiSelect id={`filter-${filter.key}`} label={filter.label} options={filter.choices} value={value} onChange={onChange} />;
  }
  return filter.choices ? (
    <Dropdown id={filter.key} label={filter.label} options={filter.choices} value={value} onChange={onChange} />
  ) : (
    <TextFilter label={filter.label} value={value} onChange={onChange} />
  );
}

export default function Filters({ resource, fields, values, onChange, onError }: Props) {
  // A filter that waits on another one that isn't set is left out.
  const waits = useMemo(() => waitsOf(resource.fields, resource.filters), [resource]);
  return (
    <>
      {fields.filter((f) => isShown(waits, f.key, values)).map((f) =>
        isRange(f) ? (
          <Range key={f.key} field={f} values={values} onChange={onChange} />
        ) : (
          <Filter
            key={f.key}
            resource={resource}
            field={f}
            value={values[f.key] ?? ''}
            onChange={(value) => onChange(f.key, value)}
            onError={onError}
          />
        ),
      )}
      {resource.filters.filter((f) => isShown(waits, f.key, values)).map((f) => (
        <Custom key={f.key} filter={f} value={values[f.key] ?? ''} onChange={(value) => onChange(f.key, value)} />
      ))}
    </>
  );
}
