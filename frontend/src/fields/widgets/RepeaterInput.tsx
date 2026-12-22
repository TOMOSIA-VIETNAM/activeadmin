import { useRef, useState } from 'react';
import type { Field } from '../../api/api';
import { Input } from '..';
import { FieldCaption, FieldHelp } from './FieldHints';
import { t } from '../../lib/i18n';
import { blankItem, errorKey, fromItems, type Item, move, titleOf, toItems } from '../values/repeater';

type Props = {
  field: Field;
  controlId?: string;
  value: unknown;
  onChange: (value: Record<string, unknown>[]) => void;
  /** The form's messages; those for this field's items are under `field.index.part`. */
  errors?: Record<string, string>;
  /** Told when items are added, removed or moved: messages by their position no longer fit. */
  onReshape?: () => void;
  onError: (e: unknown) => void;
};

/**
 * Items, each a small group of fields, to add, remove and put in order by
 * dragging or by the arrows. Drawn from the value once: afterwards the items
 * are held here and each change reports what they make.
 */
export default function RepeaterInput({ field, controlId = field.key, value, onChange, errors = {}, onReshape, onError }: Props) {
  const parts = field.items ?? [];
  const [items, setItems] = useState<Item[]>(() => toItems(value));
  const dragged = useRef<number | undefined>(undefined);
  // The items folded away; one with a message to show is never.
  const [folded, setFolded] = useState<number[]>([]);
  const failed = (at: number) => parts.some((p) => errors[errorKey(field.key, at, p.key)]);
  const change = (next: Item[]) => {
    setItems(next);
    onChange(fromItems(next));
  };
  const reshape = (next: Item[]) => {
    onReshape?.();
    change(next);
  };
  const edit = (at: number, key: string, v: unknown) =>
    change(items.map((it, i) => (i === at ? { ...it, data: { ...it.data, [key]: v } } : it)));

  return (
    <div id={controlId} className="space-y-2">
      {items.map((it, at) => {
        const shut = folded.includes(it.id) && !failed(at);
        return (
          <div
            key={it.id}
            className="rounded-md border border-slate-200 bg-slate-50/60"
            onDragOver={(e) => dragged.current !== undefined && e.preventDefault()}
            onDrop={(e) => {
              e.preventDefault();
              if (dragged.current !== undefined) reshape(move(items, dragged.current, at));
              dragged.current = undefined;
            }}
          >
            <div className="flex items-center gap-1 border-b border-slate-200 px-2 py-1 text-xs text-slate-500">
              <span
                draggable
                role="img"
                aria-label={t('form.drag_item', { n: at + 1 })}
                title={t('form.drag_item', { n: at + 1 })}
                className="cursor-grab select-none px-1 text-base leading-none"
                onDragStart={(e) => {
                  dragged.current = at;
                  e.dataTransfer.effectAllowed = 'move';
                  const box = e.currentTarget.closest('div[class*="rounded-md"]');
                  if (box) e.dataTransfer.setDragImage(box, 12, 12);
                }}
                onDragEnd={() => {
                  dragged.current = undefined;
                }}
              >
                ⠿
              </span>
              <button
                type="button"
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 text-start font-medium text-slate-700"
                aria-expanded={!shut}
                onClick={() => setFolded((f) => (f.includes(it.id) ? f.filter((id) => id !== it.id) : [...f, it.id]))}
              >
                <span aria-hidden="true">{shut ? '▸' : '▾'}</span>
                <span className="truncate">{titleOf(it.data, field.item_title, at)}</span>
                {failed(at) && <span className="text-red-600">•</span>}
              </button>
              <button type="button" className="btn-icon" aria-label={t('form.move_up', { n: at + 1 })} disabled={field.readonly || at === 0} onClick={() => reshape(move(items, at, at - 1))}>
                ↑
              </button>
              <button
                type="button"
                className="btn-icon"
                aria-label={t('form.move_down', { n: at + 1 })}
                disabled={field.readonly || at === items.length - 1}
                onClick={() => reshape(move(items, at, at + 1))}
              >
                ↓
              </button>
              <button type="button" className="btn-icon text-red-600" aria-label={t('form.remove_item', { n: at + 1 })} disabled={field.readonly} onClick={() => reshape(items.filter((_, i) => i !== at))}>
                ✕
              </button>
            </div>
            <fieldset className="grid gap-x-3 gap-y-2 p-3 sm:grid-cols-2" disabled={field.readonly} hidden={shut}>
              {parts.map((part) => {
                const message = errors[errorKey(field.key, at, part.key)];
                const wide = part.kind === 'textarea';
                return (
                  <div key={part.key} className={`min-w-0 ${wide ? 'sm:col-span-2' : ''}`}>
                    <div className="mb-0.5 text-xs font-medium text-slate-600">
                      <FieldCaption field={part} htmlFor={`${controlId}.${it.id}.${part.key}`} required={part.required} />
                    </div>
                    <Input
                      field={part}
                      controlId={`${controlId}.${it.id}.${part.key}`}
                      record={it.data}
                      value={it.data[part.key]}
                      onChange={(v) => edit(at, part.key, v)}
                      choicesUrl=""
                      uploadUrl=""
                      onError={onError}
                    />
                    <FieldHelp field={part} />
                    {message && <p className="mt-0.5 text-xs text-red-600">{message}</p>}
                  </div>
                );
              })}
            </fieldset>
          </div>
        );
      })}
      {!field.readonly && (
        <button type="button" className="btn" onClick={() => reshape([...items, blankItem(parts)])}>
          {t('form.add_item')}
        </button>
      )}
    </div>
  );
}
