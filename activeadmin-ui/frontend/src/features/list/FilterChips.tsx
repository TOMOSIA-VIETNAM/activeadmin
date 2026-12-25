import { endpoint, type Field, type Resource } from '../../api/api';
import { type Chip, chipsOf } from './chips';
import { useNamed } from '../../fields/values/choices';
import { locale, t } from '../../lib/i18n';
import type { Values } from './filtering';

export type ConditionChip = { index: number; label: string; text: string };

type Props = {
  resource: Resource;
  fields: Field[];
  /** What is applied, not what is being edited. */
  values: Values;
  conditions?: ConditionChip[];
  onRemove: (keys: string[]) => void;
  onRemoveCondition?: (index: number) => void;
  onClear: () => void;
  onError: (e: unknown) => void;
};

/** A record's name, asked of the server. */
function Related({ resource, relation, onError }: { resource: Resource; relation: NonNullable<Chip['relation']>; onError: Props['onError'] }) {
  const name = useNamed(`${endpoint(resource)}/options/${relation.field}?any=1`, relation.ids, [], onError);
  return <>{relation.ids.map(name).join(', ')}</>;
}

/** Each filter that is applied as a chip that takes it away, and a way to take them all away. */
export default function FilterChips({ resource, fields, values, conditions = [], onRemove, onRemoveCondition, onClear, onError }: Props) {
  const words = { yes: t('values.true_label'), no: t('values.false_label'), from: t('list.from'), to: t('list.to'), locale: locale() };
  const chips = chipsOf(fields, resource.filters, values, words);
  if (!chips.length && !conditions.length) return null;
  return (
    <ul aria-label={t('list.filters')} className="flex flex-wrap items-center gap-2 border-b border-slate-200 px-3 py-2 text-sm">
      {chips.map((chip) => (
        <li key={chip.id} className="inline-flex items-center gap-1 rounded-full bg-brand-50 py-0.5 ps-2.5 pe-1 text-brand-700 ring-1 ring-brand-200">
          <span>
            <span className="text-slate-500">{chip.label}:</span>{' '}
            {chip.relation ? <Related resource={resource} relation={chip.relation} onError={onError} /> : chip.text}
          </span>
          <button
            type="button"
            aria-label={t('list.remove_filter', { label: chip.label })}
            onClick={() => onRemove(chip.keys)}
            className="cursor-pointer rounded-full px-1.5 leading-none hover:bg-brand-100"
          >
            ×
          </button>
        </li>
      ))}
      {conditions.map((condition) => (
        <li key={`df-${condition.index}`} className="inline-flex items-center gap-1 rounded-full bg-brand-50 py-0.5 ps-2.5 pe-1 text-brand-700 ring-1 ring-brand-200">
          <span>
            <span className="text-slate-500">{condition.label}:</span> {condition.text}
          </span>
          <button
            type="button"
            aria-label={t('list.remove_filter', { label: condition.label })}
            onClick={() => onRemoveCondition?.(condition.index)}
            className="cursor-pointer rounded-full px-1.5 leading-none hover:bg-brand-100"
          >
            ×
          </button>
        </li>
      ))}
      <li>
        <button type="button" className="cursor-pointer text-slate-500 underline hover:text-slate-800" onClick={onClear}>
          {t('list.clear_all')}
        </button>
      </li>
    </ul>
  );
}
