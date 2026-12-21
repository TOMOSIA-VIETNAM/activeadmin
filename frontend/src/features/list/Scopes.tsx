import type { Resource } from '../../api/api';
import { locale, t } from '../../lib/i18n';

type Props = {
  resource: Resource;
  current: string;
  /** How many rows each tab holds, if the resource counts them. */
  counts?: Record<string, number>;
  onChange: (key: string) => void;
};

/** Tabs over a list: everything, unless left out, then each scope. */
export default function Scopes({ resource, current, counts, onChange }: Props) {
  const { scopes, without_all } = resource;
  if (scopes.length === 0) return null;
  const all = without_all ? [] : [{ key: '', label: t('list.all') }];
  return (
    <div className="flex gap-1 overflow-x-auto border-b border-slate-200 px-1 pt-1">
      {[...all, ...scopes].map((s) => (
        <button
          key={s.key}
          type="button"
          aria-pressed={s.key === current}
          className="cursor-pointer whitespace-nowrap border-b-2 border-transparent px-3 py-1.5 text-sm text-slate-500 hover:text-slate-900 aria-pressed:border-brand-600 aria-pressed:font-medium aria-pressed:text-brand-700"
          onClick={() => onChange(s.key)}
        >
          {s.label}
          {counts?.[s.key] !== undefined && (
            <span className="ms-1.5 text-xs tabular-nums text-slate-400">{counts[s.key].toLocaleString(locale())}</span>
          )}
        </button>
      ))}
    </div>
  );
}
