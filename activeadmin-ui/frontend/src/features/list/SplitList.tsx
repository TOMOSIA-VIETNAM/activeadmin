import { type KeyboardEvent, useRef, useState } from 'react';
import { type NoticeContent, type Resource, type Row, titleOf } from '../../api/api';
import { mayLeave } from '../../app/route';
import { t, recordMessage } from '../../lib/i18n';
import Form from '../record/Form';
import Show from '../record/Show';

type Props = {
  resource: Resource;
  resources: Resource[];
  rows: Row[];
  empty: string;
  onChanged: (notice: NoticeContent) => void;
  onError: (error: unknown) => void;
};

export default function SplitList({ resource, resources, rows, empty, onChanged, onError }: Props) {
  const [selected, setSelected] = useState<Row['id']>();
  const [editing, setEditing] = useState<Row>();
  const [saving, setSaving] = useState(false);
  const controls = useRef<HTMLUListElement>(null);
  const row = editing ?? rows.find(record => record.id === selected) ?? rows[0];
  const summary = resource.fields.find(field => field.kind === 'text' && field.on_index);
  const choose = (next: Row) => {
    if (row?.id === next.id || saving || !mayLeave()) return false;
    setSelected(next.id);
    setEditing(undefined);
    return true;
  };
  const step = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const direction = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
    if (!direction) return;
    event.preventDefault();
    const next = rows[index + direction];
    if (next && choose(next)) controls.current?.querySelectorAll('button')[index + direction]?.focus();
  };

  return (
    <div className="grid min-w-0 lg:grid-cols-[minmax(12rem,1fr)_minmax(0,3fr)]">
      <ul ref={controls} aria-label={t('split_view.records')}
        className="max-h-60 overflow-y-auto border-b border-slate-200 lg:max-h-[70vh] lg:border-e lg:border-b-0">
        {!rows.length && <li className="p-3 text-sm text-slate-600">{empty}</li>}
        {rows.map((item, index) => {
          const active = item.id === row?.id;
          const label = titleOf(resource, item.id, item);
          const text = summary && !item._hidden?.includes(summary.key) ? item[summary.key] : undefined;
          return (
            <li key={item.id}>
              <button type="button" aria-current={active ? true : undefined} disabled={saving}
                className={`w-full border-b border-slate-100 px-3 py-2 text-start text-sm wrap-anywhere hover:bg-slate-50 ${active ? 'bg-brand-50 font-semibold text-brand-800' : 'text-slate-800'}`}
                onClick={() => choose(item)} onKeyDown={event => step(event, index)}>
                {label}
                {typeof text === 'string' && text && text !== label && <span className="block truncate text-xs font-normal text-slate-600">{text}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <section aria-label={t('split_view.detail')} className="min-w-0 p-3">
        {editing ? (
          <>
            <h2 className="mb-3 text-xl font-semibold">{t('form.edit_record', { title: titleOf(resource, editing.id, editing) })}</h2>
            <Form key={editing.id} {...{ resource, resources, onError }} id={String(editing.id)} query=""
              embedded={{
                onSaving: setSaving,
                onSave: () => {
                  setEditing(undefined);
                  onChanged(recordMessage(resource.name, 'updated'));
                },
                onCancel: () => { if (mayLeave()) setEditing(undefined); },
              }} />
          </>
        ) : row && <Show key={row.id} {...{ resource, resources, onError }} id={String(row.id)} query=""
          pane={{
            edit: () => { setSelected(row.id); setEditing(row); },
            changed: onChanged,
          }} />}
      </section>
    </div>
  );
}
