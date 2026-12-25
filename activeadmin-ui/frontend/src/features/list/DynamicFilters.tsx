import { useState } from 'react';
import { endpoint, type Field, type Resource } from '../../api/api';
import OptionSelect from '../../fields/widgets/OptionSelect';
import RecordSelect from '../../fields/widgets/RecordSelect';
import { t } from '../../lib/i18n';
import { type DynamicCondition, needsValue, operators } from './dynamic';

type Props = {
  resource: Resource;
  /** Eight conditions are the most the list keeps. */
  full: boolean;
  onAdd: (condition: DynamicCondition) => void;
  onError: (error: unknown) => void;
};

/** A field, an operator and a value, added as one condition. */
export default function DynamicFilters({ resource, full, onAdd, onError }: Props) {
  const fields = resource.fields.filter((field) => field.filterable && operators(field.kind).length > 0);
  const [fieldKey, setFieldKey] = useState(fields[0]?.key ?? '');
  const [op, setOp] = useState(() => operators(fields[0]?.kind ?? '')[0] ?? '');
  const [value, setValue] = useState('');
  const field = fields.find((item) => item.key === fieldKey) ?? fields[0];
  if (!field) return null;
  const ops = operators(field.kind);
  const chosen = ops.includes(op) ? op : ops[0];
  const ready = !full && !!chosen && (!needsValue(chosen) || value.trim() !== '');

  const pickField = (key: string) => {
    const next = fields.find((item) => item.key === key);
    setFieldKey(key);
    setOp(operators(next?.kind ?? '')[0] ?? '');
    setValue('');
  };

  const add = () => {
    if (!ready || !chosen) return;
    onAdd({ field: field.key, op: chosen, value: needsValue(chosen) ? value.trim() : '' });
    setValue('');
  };

  return (
    <div className="flex w-full flex-wrap items-center gap-2">
      <select
        className="input w-auto"
        aria-label={t('list.condition_field')}
        value={field.key}
        onChange={(event) => pickField(event.target.value)}
      >
        {fields.map((item) => (
          <option key={item.key} value={item.key}>{item.label}</option>
        ))}
      </select>
      <select
        className="input w-auto"
        aria-label={t('list.condition_operator')}
        value={chosen}
        onChange={(event) => {
          setOp(event.target.value);
          setValue('');
        }}
      >
        {ops.map((item) => (
          <option key={item} value={item}>{t(`list.op_${item}`)}</option>
        ))}
      </select>
      {needsValue(chosen) && (
        <Value
          resource={resource}
          field={field}
          op={chosen}
          value={value}
          onChange={setValue}
          onError={onError}
        />
      )}
      <button type="button" className="btn" disabled={!ready} onClick={add}>
        {t('list.add_condition')}
      </button>
    </div>
  );
}

function Value({
  resource, field, op, value, onChange, onError,
}: {
  resource: Resource;
  field: Field;
  op: string;
  value: string;
  onChange: (value: string) => void;
  onError: (error: unknown) => void;
}) {
  const label = t('list.condition_value');
  if (field.kind === 'belongs_to') {
    return (
      <RecordSelect
        url={`${endpoint(resource)}/options/${field.key}?any=1`}
        value={value}
        onChange={onChange}
        none={label}
        className="input w-auto"
        label={label}
        onError={onError}
      />
    );
  }
  if (field.kind === 'boolean') {
    return (
      <OptionSelect
        id={`condition-${field.key}`}
        label={label}
        className="input w-auto"
        none={label}
        allowBlank={false}
        value={value}
        onChange={onChange}
        options={[
          { value: 'true', label: t('values.true_label') },
          { value: 'false', label: t('values.false_label') },
        ]}
      />
    );
  }
  if (['select', 'status', 'country', 'multi_select'].includes(field.kind) && field.options.length > 0) {
    return (
      <OptionSelect
        id={`condition-${field.key}`}
        label={label}
        className="input w-auto"
        none={label}
        allowBlank={false}
        value={value}
        onChange={onChange}
        options={field.options}
      />
    );
  }
  const type = field.kind === 'date' || (field.kind === 'datetime' && (op === 'from' || op === 'to'))
    ? 'date'
    : field.kind === 'time'
      ? 'time'
      : field.kind === 'number' || field.kind === 'money'
        ? 'number'
        : 'text';
  return (
    <input
      className="input w-40"
      aria-label={label}
      type={type}
      value={value}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}
