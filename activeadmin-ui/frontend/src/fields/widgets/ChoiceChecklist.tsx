import { useState } from 'react';
import type { Field } from '../../api/api';
import { locale, t } from '../../lib/i18n';

export default function ChoiceChecklist({ field, controlId = field.key, value, onChange }: {
  field: Field;
  controlId?: string;
  value: string[];
  onChange: (value: string[]) => void;
}) {
  const [search, setSearch] = useState('');
  const settings = field.checkbox_list;
  const typed = search.trim().toLocaleLowerCase(locale());
  const shown = field.options.filter((option) => {
    const description = settings?.details[option.value]?.description ?? '';
    return [option.label, description].some((text) => text.toLocaleLowerCase(locale()).includes(typed));
  });
  const toggle = (key: string, enabled: boolean) => onChange(
    field.options.map(({ value: key }) => key).filter((option) => option === key ? enabled : value.includes(option)),
  );
  return (
    <fieldset id={controlId} aria-label={field.label} className="space-y-2">
      {settings?.searchable && (
        <input type="search" className="input" aria-label={t('form.search_choices')} placeholder={t('form.search_choices')} value={search} onChange={(event) => setSearch(event.target.value)} />
      )}
      <div className="max-h-64 space-y-1 overflow-y-auto">
        {shown.map((option) => {
          const detail = settings?.details[option.value];
          return (
            <label key={option.value} className="flex cursor-pointer items-center gap-2 py-1">
              <input type="checkbox" className="checkbox" aria-label={option.label} checked={value.includes(option.value)} onChange={(event) => toggle(option.value, event.target.checked)} />
              {detail?.image && <img src={detail.image} width={32} height={32} alt="" loading="lazy" referrerPolicy="no-referrer" className="size-8 rounded object-cover" />}
              <span>
                <span className="block text-sm font-medium">{option.label}</span>
                {detail?.description && <span className="block text-xs text-slate-500">{detail.description}</span>}
              </span>
            </label>
          );
        })}
        {shown.length === 0 && <p role="status" className="text-sm text-slate-500">{t('form.no_matches')}</p>}
      </div>
    </fieldset>
  );
}
