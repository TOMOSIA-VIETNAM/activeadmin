import { useState } from 'react';
import { t } from '../../lib/i18n';
import { addTags } from '../values/tags';

type Props = {
  id: string;
  value: string[];
  onChange: (value: string[]) => void;
  suggestions: string[];
  /** Whether only the suggestions may be chosen. */
  only?: boolean;
};

/** Tags typed one after another, each removable. */
export default function TagsInput({ id, value, onChange, suggestions, only }: Props) {
  const [text, setText] = useState('');
  const list = `${id}-suggestions`;

  const take = (typed: string) => {
    const next = addTags(value, typed, only ? suggestions : undefined);
    if (next.length > value.length) onChange(next);
    setText('');
  };

  return (
    <div className="flex flex-wrap items-center gap-x-1.5 gap-y-1">
      {value.map((tag) => (
        <span key={tag} className="my-1 flex items-center gap-1 rounded-full bg-slate-100 py-0.5 pe-1 ps-2 text-xs font-medium text-slate-700">
          {tag}
          <button
            type="button"
            className="cursor-pointer px-1 text-slate-400 hover:text-red-600"
            aria-label={t('form.remove_tag', { tag })}
            // Keeps the box focused: leaving it would add what's half typed.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => onChange(value.filter((other) => other !== tag))}
          >
            ✕
          </button>
        </span>
      ))}
      <input
        id={id}
        className="input min-w-40 flex-1"
        list={list}
        placeholder={t('form.add_tag')}
        value={text}
        onChange={(e) => {
          const typed = e.target.value;
          // A suggestion picked from the list is whole already.
          if (typed.includes(',') || (only && suggestions.includes(typed))) take(typed);
          else setText(typed);
        }}
        onBlur={() => take(text)}
        onKeyDown={(e) => {
          // With nothing typed, Enter saves as it does elsewhere.
          if (e.key === 'Enter' && text.trim()) {
            e.preventDefault();
            take(text);
          }
        }}
      />
      <datalist id={list}>
        {suggestions.filter((tag) => !value.includes(tag)).map((tag) => (
          <option key={tag} value={tag} />
        ))}
      </datalist>
    </div>
  );
}
