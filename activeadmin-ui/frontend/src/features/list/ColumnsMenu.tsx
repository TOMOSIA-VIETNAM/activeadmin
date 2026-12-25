import { useState } from 'react';
import type { Field, Resource } from '../../api/api';
import { t } from '../../lib/i18n';
import { arranged, type Chosen, movedColumn, toggledColumn } from './chosenColumns';

type Props = {
  resource: Resource;
  /** Every column the list could have, in the resource's order. */
  columns: Field[];
  chosen: Chosen | undefined;
  onChange: (chosen: Chosen | undefined) => void;
};

/** A menu to turn columns on and off, and to move them. */
export default function ColumnsMenu({ resource, columns, chosen, onChange }: Props) {
  const [dragged, setDragged] = useState<string>();
  const options = resource;
  const reorderable = !!resource.reorderable_columns;
  const list = arranged(columns, chosen, { reorderable });
  const hidden = chosen ? chosen.hidden : columns.filter((f) => f.hidden_by_default).map((f) => f.key);
  const label = (f: Field) => f.label;

  const move = (key: string, to: number) => onChange(movedColumn(columns, chosen, options, key, to));

  return (
    <details className="relative">
      <summary className="btn cursor-pointer list-none">{t('list.columns')}</summary>
      <div className="absolute end-0 z-30 mt-1 w-64 rounded-md border border-slate-200 bg-white p-2 shadow-lg">
        <ul className="max-h-80 overflow-y-auto">
          {list.map((f, at) => (
            <li
              key={f.key}
              draggable={reorderable}
              onDragStart={() => setDragged(f.key)}
              onDragOver={(e) => reorderable && e.preventDefault()}
              onDrop={() => {
                if (dragged && dragged !== f.key) move(dragged, at);
                setDragged(undefined);
              }}
              className="flex items-center gap-2 rounded px-1 py-1 hover:bg-slate-50"
            >
              <label
                className={`flex min-w-0 flex-1 items-center gap-2 text-sm ${f.toggleable ? 'cursor-pointer' : 'cursor-default text-slate-500'}`}
                title={f.toggleable ? undefined : t('list.column_fixed')}
              >
                <input
                  type="checkbox"
                  checked={!(f.toggleable && hidden.includes(f.key))}
                  disabled={!f.toggleable}
                  onChange={() => onChange(toggledColumn(columns, chosen, options, f.key))}
                />
                <span className="truncate">{label(f)}</span>
              </label>
              {reorderable && (
                <span className="flex shrink-0">
                  <button type="button" className="px-1 text-slate-500 disabled:opacity-30" disabled={at === 0} aria-label={t('list.column_up', { column: label(f) })} onClick={() => move(f.key, at - 1)}>↑</button>
                  <button type="button" className="px-1 text-slate-500 disabled:opacity-30" disabled={at === list.length - 1} aria-label={t('list.column_down', { column: label(f) })} onClick={() => move(f.key, at + 1)}>↓</button>
                </span>
              )}
            </li>
          ))}
        </ul>
        <button type="button" className="btn mt-2 w-full" disabled={!chosen} onClick={() => onChange(undefined)}>
          {t('list.columns_reset')}
        </button>
      </div>
    </details>
  );
}
