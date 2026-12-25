import { useRef, useState } from 'react';
import type { Option } from './Combobox';
import { toggled } from '../../features/list/filtering';
import { t } from '../../lib/i18n';

type Props = {
  id: string;
  label: string;
  options: Option[];
  /** The values picked, separated by commas. */
  value: string;
  onChange: (value: string) => void;
  /** A box to search with, when `options` are only those that match it and those picked. */
  search?: { text: string; onText: (text: string) => void; none: boolean };
};

/** Picks any number of a list: a button that opens a list of checkboxes. */
export default function MultiSelect({ id, label, options, value, onChange, search }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const picked = value ? value.split(',') : [];
  const said =
    picked.length === 0
      ? t('list.all')
      : picked.length === 1
        ? (options.find((o) => o.value === picked[0])?.label ?? value)
        : t('list.selected', { count: picked.length });

  // The list goes in the top layer, so nothing cuts it off; placed by hand.
  const place = (list: HTMLElement) => {
    const at = button.current!.getBoundingClientRect();
    list.style.maxHeight = `${window.innerHeight - at.bottom - 12}px`;
    list.style.minWidth = `${at.width}px`;
    list.style.left = `${Math.max(8, Math.min(at.left, window.innerWidth - list.offsetWidth - 8))}px`;
    list.style.top = `${at.bottom + 4}px`;
  };

  return (
    <div className="flex flex-col gap-1 text-sm text-slate-500">
      <span aria-hidden>{label}</span>
      <button
        ref={button}
        type="button"
        className="input w-full cursor-pointer text-start"
        aria-label={`${label}: ${said}`}
        aria-expanded={open}
        popoverTarget={id}
      >
        {said}
      </button>
      <div
        id={id}
        popover="auto"
        role="group"
        aria-label={label}
        className="inset-auto m-0 overflow-y-auto rounded-md border border-slate-200 bg-white py-1 text-sm text-slate-900 shadow-lg"
        onToggle={(e) => {
          const shown = e.newState === 'open';
          setOpen(shown);
          if (shown) place(e.currentTarget);
        }}
      >
        {search && (
          <div className="px-3 py-1.5">
            <input
              type="search"
              className="input"
              aria-label={`${label}: ${t('form.type_to_search')}`}
              placeholder={t('form.type_to_search')}
              value={search.text}
              onChange={(e) => search.onText(e.target.value)}
              // Not to send the form the filters are in.
              onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
            />
          </div>
        )}
        {options.map((o) => (
          <label key={o.value} className="flex cursor-pointer items-center gap-2 px-3 py-1.5 hover:bg-slate-50">
            <input
              type="checkbox"
              className="checkbox"
              checked={picked.includes(o.value)}
              onChange={() => onChange(toggled(value, o.value, options.map((all) => all.value)))}
            />
            {o.label}
          </label>
        ))}
        {search?.none && <p role="status" className="px-3 py-1.5 text-slate-400">{t('form.no_matches')}</p>}
      </div>
    </div>
  );
}
