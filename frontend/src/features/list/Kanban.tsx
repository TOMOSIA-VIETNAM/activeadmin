import { type DragEvent, useRef, useState } from 'react';
import { href } from '../../app/route';
import { ApiError, endpoint, type Id, type Resource, type Row, request, shortId } from '../../api/api';
import Icon from '../../components/Icon';
import { t } from '../../lib/i18n';
import { segment } from '../../lib/ids.ts';

type Props = {
  resource: Resource;
  rows: Row[];
  onSaved: (message: string) => void;
  onError: (error: unknown) => void;
};

export default function Kanban({ resource, rows, onSaved, onError }: Props) {
  const configuration = resource.kanban!;
  const field = resource.fields.find(({ key }) => key === configuration.field)!;
  const [source, setSource] = useState<Id>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  const pending = useRef(false);

  const canMove = (row: Row) => configuration.movable && (row._can ?? resource.can).update
    && !row._held_by && !row._hidden?.includes(field.key) && !row._locked?.includes(field.key);

  const columns = new Map<string, Row[]>(field.options.map(({ value }) => [value, []]));
  const unassigned: Row[] = [];
  for (const row of rows) {
    const column = row._hidden?.includes(field.key) || typeof row[field.key] !== 'string'
      ? undefined : columns.get(row[field.key] as string);
    (column ?? unassigned).push(row);
  }

  async function move(row: Row, to: string) {
    setSource(undefined);
    if (pending.current || !canMove(row) || row[field.key] === to || !columns.has(to)) return;
    pending.current = true;
    setBusy(true);
    setFailure('');
    try {
      const saved = await request<Row>(endpoint(resource, row.id), 'PATCH', {
        [field.key]: to,
        _version: row._version,
      });
      const moved = saved[field.key] === to;
      if (!moved) setFailure(t('kanban.move_failed'));
      onSaved(moved ? t('kanban.moved') : '');
    } catch (error) {
      if (error instanceof ApiError && error.status !== 401) {
        setFailure(error.fields[field.key] ?? error.message);
        onSaved('');
      } else {
        onError(error);
      }
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  const dragged = rows.find((row) => row.id === source);
  const dragOver = (event: DragEvent, target: string) => {
    if (dragged && !busy && canMove(dragged) && dragged[field.key] !== target) {
      event.preventDefault();
      event.dataTransfer.dropEffect = 'move';
    }
  };

  const lanes = field.options.map(({ value, label }) => ({
    value: value as string | null, label, cards: columns.get(value) ?? [],
  }));
  if (unassigned.length) lanes.push({ value: null, label: t('kanban.unassigned'), cards: unassigned });

  return (
    <div role="region" aria-label={t('kanban.title')} aria-busy={busy}>
      {failure && <p role="alert" className="px-3 pt-3 text-sm text-red-700">{failure}</p>}
      <div className="flex items-start gap-3 overflow-x-auto p-3">
      {lanes.map(({ value, label, cards }) => (
        <section key={value ?? ''} aria-label={label}
          className="w-64 shrink-0 space-y-3 rounded-lg border border-slate-200 bg-slate-50 p-3"
          onDragOver={value === null ? undefined : (event) => dragOver(event, value)}
          onDrop={value === null ? undefined : (event) => {
            if (!dragged) return;
            event.preventDefault();
            void move(dragged, value);
          }}>
          <h3 className="flex items-start justify-between gap-2 text-sm font-semibold">
            <span className="break-words">{label}</span>
            <span className="rounded bg-slate-200 px-1.5 text-xs text-slate-700">{cards.length}</span>
          </h3>
          {cards.length === 0 && <p className="py-3 text-sm text-slate-500">{t('kanban.empty_column')}</p>}
          <ul className="space-y-2">
            {cards.map((row) => {
              const card = row._kanban;
              const title = card?.title || shortId(row.id);
              return (
                <li key={row.id} className="space-y-2 rounded-md border border-slate-200 bg-white p-3 text-sm shadow-sm">
                  {card?.cover && <img src={card.cover} alt="" loading="lazy" className="h-24 w-full rounded object-cover" />}
                  <div className="flex items-start justify-between gap-2">
                    <a href={href(`${row._record_resource ?? resource.name}/${segment(row.id)}`)} className="min-w-0 break-words font-semibold text-brand-700 hover:underline">{title}</a>
                    {canMove(row) && (
                      <span aria-hidden="true" draggable={!busy} className="hidden cursor-grab text-slate-500 pointer-fine:block"
                        title={t('kanban.drag', { record: title })}
                        onDragStart={(event) => {
                          event.dataTransfer.effectAllowed = 'move';
                          event.dataTransfer.setData('text/plain', String(row.id));
                          setSource(row.id);
                        }}
                        onDragEnd={() => setSource(undefined)}>
                        <Icon name="grip" />
                      </span>
                    )}
                  </div>
                  {card?.body && <p className="whitespace-pre-wrap break-words text-slate-600">{card.body}</p>}
                  {card?.badge && <span className="break-words rounded bg-brand-50 px-1 py-0.5 text-xs text-brand-800">{card.badge}</span>}
                  {canMove(row) && (
                    <select className="input w-full text-xs" value="" disabled={busy}
                      aria-label={t('kanban.move_record', { record: title })}
                      onChange={(event) => void move(row, event.target.value)}>
                      <option value="" disabled>{t('kanban.move')}</option>
                      {field.options.filter((option) => option.value !== value).map((option) => (
                        <option key={option.value} value={option.value}>{option.label}</option>
                      ))}
                    </select>
                  )}
                </li>
              );
            })}
          </ul>
        </section>
      ))}
      </div>
    </div>
  );
}
