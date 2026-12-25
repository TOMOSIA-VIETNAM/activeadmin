import { useState } from 'react';
import { selectedReference } from '../values/reference';
import type { Id } from '../../api/api';
import { nameOf, useChoices, useMatches, useNamed } from '../values/choices';
import { t } from '../../lib/i18n';
import Icon from '../../components/Icon';
import RecordSelect from '../widgets/RecordSelect';
import type { InputProps, Take } from './types';

export const belongsTo: Take = ({ field, controlId = field.key, value, onChange, choicesUrl, onError, onQuickCreate }) => (
  <div className="flex items-start gap-2">
    <div className="min-w-0 flex-1">
      <RecordSelect
        id={controlId}
        url={choicesUrl}
        value={String(value ?? '')}
        onChange={onChange}
        none={t('form.choose')}
        className="input"
        onError={onError}
      />
    </div>
    {field.can_create && field.target && onQuickCreate && (
      <button
        className="btn"
        type="button"
        aria-label={t('quick_create.add', { field: field.label })}
        onClick={() => onQuickCreate(field.target!.resource, choicesUrl, onChange)}
      >
        <Icon name="plus" />
      </button>
    )}
  </div>
);

export const belongsToAny: Take = ({ field, controlId = field.key, value, onChange, choicesUrl, onError }) => {
  const selected = selectedReference(value);
  const targets = field.reference?.targets ?? [];
  const type = targets.some((target) => target.resource === selected?.type) ? selected?.type : undefined;
  const url = `${choicesUrl}${choicesUrl.includes('?') ? '&' : '?'}${new URLSearchParams({ type: type ?? '' })}`;
  return (
    <div className="space-y-2">
      <label className="block space-y-1 text-sm">
        <span>{t('reference.type')}</span>
        <select
          id={controlId}
          className="input"
          value={type ?? ''}
          onChange={(event) => onChange(event.target.value ? { type: event.target.value, id: '' } : null)}
        >
          <option value="">{t('reference.choose_type')}</option>
          {targets.map(({ resource, label }) => <option key={resource} value={resource}>{label}</option>)}
        </select>
      </label>
      {type && (
        <div className="space-y-1">
          <label htmlFor={`${controlId}-record`} className="text-sm">{t('reference.record')}</label>
          <RecordSelect
            key={type}
            id={`${controlId}-record`}
            url={url}
            value={String(selected?.id ?? '')}
            onChange={(id) => onChange({ type, id })}
            none={t('form.choose')}
            className="input"
            onError={onError}
          />
        </div>
      )}
    </div>
  );
};

/** One checkbox per record that can be linked, with a search when there are many. */
function Checks({ field, controlId = field.key, value, onChange, choicesUrl, onError }: InputProps) {
  const { first, searchable } = useChoices(choicesUrl, onError);
  const [text, setText] = useState('');
  const matches = useMatches(choicesUrl, text, onError);
  const chosen = Array.isArray(value) ? (value as Id[]) : [];
  const name = useNamed(choicesUrl, first ? chosen.map(String) : [], [...(first ?? []), ...(matches ?? [])], onError);

  if (!first) return <p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>;
  const offered = (searchable ? (matches ?? first) : first).map((c) => c.id);
  // What's ticked stays in sight, so saving never drops it unseen.
  const pinned = searchable ? chosen : chosen.filter((id) => !offered.includes(id));
  const ids = [...pinned, ...offered.filter((id) => !pinned.includes(id))];
  if (ids.length === 0 && !searchable) return <p className="py-2 text-sm text-slate-400">{t('list.empty')}</p>;
  return (
    <div className="space-y-2">
      {searchable && (
        <input
          type="search"
          className="input"
          aria-label={`${field.label}: ${t('form.type_to_search')}`}
          placeholder={t('form.type_to_search')}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
        />
      )}
      <fieldset id={controlId} className="max-h-48 space-y-1 overflow-y-auto rounded-md border border-slate-300 bg-white px-3 py-1.5 text-sm">
        {ids.map((id) => (
          <label key={id} className="flex items-center gap-2">
            <input
              type="checkbox"
              className="checkbox"
              checked={chosen.includes(id)}
              onChange={(e) => onChange(e.target.checked ? [...chosen, id] : chosen.filter((other) => other !== id))}
            />
            {name(String(id))}
          </label>
        ))}
        {matches?.length === 0 && <p className="text-slate-400">{t('form.no_matches')}</p>}
      </fieldset>
    </div>
  );
}

/**
 * Two lists, Available and Chosen. Available is searched on the server, so it
 * suits a table too large to tick through. Each list is a native multiple
 * select: arrow keys and Shift or Ctrl pick several, and the buttons (or a
 * double click) move what is picked.
 */
function DualList({ field, controlId = field.key, value, onChange, choicesUrl, onError }: InputProps) {
  const { first } = useChoices(choicesUrl, onError);
  const [text, setText] = useState('');
  const matches = useMatches(choicesUrl, text, onError);
  const [toAdd, setToAdd] = useState<string[]>([]);
  const [toRemove, setToRemove] = useState<string[]>([]);
  const chosen = (Array.isArray(value) ? value : []).map(String);
  const name = useNamed(choicesUrl, first ? chosen : [], [...(first ?? []), ...(matches ?? [])], onError);

  if (!first) return <p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>;
  const available = (matches ?? first).filter((c) => !chosen.includes(String(c.id)));
  const picked = (e: React.ChangeEvent<HTMLSelectElement>) => [...e.target.selectedOptions].map((o) => o.value);
  const add = (ids: string[]) => {
    onChange([...chosen, ...ids.filter((id) => !chosen.includes(id))]);
    setToAdd([]);
  };
  const remove = (ids: string[]) => {
    onChange(chosen.filter((id) => !ids.includes(id)));
    setToRemove([]);
  };
  const list = 'input h-48 w-full';
  return (
    <div id={controlId} className="grid gap-2 md:grid-cols-[1fr_auto_1fr] md:items-center">
      <div className="space-y-1">
        <label htmlFor={`${controlId}-available`} className="text-sm">{t('form.dual_available')}</label>
        <input
          type="search"
          className="input"
          aria-label={`${field.label}: ${t('form.type_to_search')}`}
          placeholder={t('form.type_to_search')}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
        />
        <select id={`${controlId}-available`} multiple className={list} value={toAdd} onChange={(e) => setToAdd(picked(e))}>
          {available.map((c) => (
            <option key={String(c.id)} value={String(c.id)} onDoubleClick={() => add([String(c.id)])}>{nameOf(c)}</option>
          ))}
        </select>
        {matches?.length === 0 && <p className="text-sm text-slate-400">{t('form.no_matches')}</p>}
      </div>
      <div className="flex gap-2 md:flex-col">
        <button type="button" className="btn justify-center" aria-label={t('form.dual_add')} title={t('form.dual_add')} disabled={!toAdd.length} onClick={() => add(toAdd)}><span aria-hidden dir="ltr">→</span></button>
        <button type="button" className="btn justify-center" aria-label={t('form.dual_remove')} title={t('form.dual_remove')} disabled={!toRemove.length} onClick={() => remove(toRemove)}><span aria-hidden dir="ltr">←</span></button>
      </div>
      <div className="space-y-1">
        <label htmlFor={`${controlId}-chosen`} className="text-sm">{t('form.dual_chosen')} ({chosen.length})</label>
        <select id={`${controlId}-chosen`} multiple className={`${list} md:mt-[2.375rem]`} value={toRemove} onChange={(e) => setToRemove(picked(e))}>
          {chosen.map((id) => (
            <option key={id} value={id} onDoubleClick={() => remove([id])}>{name(id)}</option>
          ))}
        </select>
      </div>
    </div>
  );
}

export const manyToMany: Take = (props) => (props.field.dual_list ? <DualList {...props} /> : <Checks {...props} />);
