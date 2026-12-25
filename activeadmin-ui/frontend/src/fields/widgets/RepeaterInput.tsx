import { Fragment, type PointerEvent, useRef, useState } from 'react';
import { Input } from '..';
import type { InputProps } from '../inputs/types';
import { FieldCaption, FieldHelp } from './FieldHints';
import { t } from '../../lib/i18n';
import Icon, { MenuIcon } from '../../components/Icon';
import { blankItem, copyItem, dropIndex, errorKey, fromItems, hasItemErrors, type Item, move, partUrl, schemaOf, titleOf, toItems } from '../values/repeater';
import BlockMenu from './BlockMenu';

/** How close to the top or bottom of the window a drag scrolls the page. */
const EDGE = 60;

/**
 * Items, each a small group of fields, to add, remove and put in order by
 * dragging or by the arrows. The items of `blocks` each choose their group,
 * and can be copied and added between others. Drawn from the value once: afterwards the items
 * are held here and each change reports what they make.
 */
export default function RepeaterInput(props: InputProps) {
  const { field, value, onChange, choicesUrl, uploadUrl, uploadRecord, savedUrl, onBusy, onReshape, onError, errors = {} } = props;
  const controlId = props.controlId ?? field.key;
  const path = props.path ?? field.key;
  const blocks = field.kind === 'blocks' ? (field.items ?? []) : undefined;
  const [items, setItems] = useState<Item[]>(() => toItems(field, value));
  // Uploads finish later: change what's there then, not what was there when they began.
  const latest = useRef(items);
  latest.current = items;
  const list = useRef<HTMLDivElement>(null);
  // The item being dragged, and where it would land.
  const [drag, setDrag] = useState<{ id: number; to: number }>();
  // The items folded away; one with a message to show is never.
  const [folded, setFolded] = useState<number[]>([]);
  const failed = (at: number) => hasItemErrors(`${path}.${at}`, errors);
  const change = (next: Item[]) => {
    latest.current = next;
    setItems(next);
    onChange(fromItems(next));
  };
  const reshape = (next: Item[]) => {
    onReshape?.(path);
    change(next);
  };
  const edit = (id: number, key: string, v: unknown) => {
    // It may be gone by now.
    if (latest.current.some((it) => it.id === id)) {
      change(latest.current.map((it) => (it.id === id ? { ...it, data: { ...it.data, [key]: v } } : it)));
    }
  };

  const landing = (id: number, y: number) => {
    // Only this list's own items, not those of a list inside one.
    const boxes = [...(list.current?.querySelectorAll(':scope > [data-item]') ?? [])].map((el) => el.getBoundingClientRect());
    return dropIndex(y, boxes, latest.current.findIndex((it) => it.id === id));
  };
  const follow = (event: PointerEvent<HTMLElement>) => {
    if (!drag) return;
    const past = event.clientY < EDGE ? event.clientY - EDGE : Math.max(0, event.clientY - (window.innerHeight - EDGE));
    // The handle takes touches for itself, so the page wouldn't scroll on its own.
    if (past) window.scrollBy(0, past / 4);
    setDrag({ id: drag.id, to: landing(drag.id, event.clientY) });
  };
  const drop = () => {
    if (!drag) return;
    const from = latest.current.findIndex((it) => it.id === drag.id);
    if (from >= 0 && from !== drag.to) reshape(move(latest.current, from, drag.to));
    setDrag(undefined);
  };
  const insert = (at: number, added: Item) => reshape([...latest.current.slice(0, at), added, ...latest.current.slice(at)]);
  const addBlock = (at: number) => (block: (typeof field)) => insert(at, blankItem(block.items ?? [], block.key));
  // Blocks and the items of a list are called by their own words.
  const say = (item: string, block: string, n: number) => t(blocks ? block : item, { n });
  const dragging = drag ? items.findIndex((it) => it.id === drag.id) : -1;

  return (
    <div id={controlId} ref={list} className="space-y-2">
      {items.map((it, at) => {
        const schema = schemaOf(field, it.type);
        const shut = folded.includes(it.id) && !failed(at);
        // A line above or below the item the dragged one would take the place of.
        const marked = drag && drag.to === at && dragging !== at;
        const mark = marked ? (dragging > at ? 'border-t-2 border-t-brand-500' : 'border-b-2 border-b-brand-500') : '';
        const drawn = (
          <div data-item className={`rounded-md border border-slate-200 bg-slate-50/60 ${mark} ${dragging === at ? 'opacity-60' : ''}`}>
            <div className="flex items-center gap-1 border-b border-slate-200 px-2 py-1 text-xs text-slate-500">
              <span
                role="img"
                aria-label={say('form.drag_item', 'form.drag_block', at + 1)}
                title={say('form.drag_item', 'form.drag_block', at + 1)}
                className={`touch-none select-none px-2 py-1 text-base leading-none ${field.readonly ? 'opacity-40' : drag ? 'cursor-grabbing' : 'cursor-grab'}`}
                onPointerDown={(e) => {
                  if (field.readonly || e.button !== 0) return;
                  e.preventDefault();
                  e.currentTarget.setPointerCapture(e.pointerId);
                  setDrag({ id: it.id, to: at });
                }}
                onPointerMove={follow}
                onPointerUp={drop}
                onPointerCancel={() => setDrag(undefined)}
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
                {schema?.icon && blocks && <MenuIcon icon={schema.icon} />}
                {blocks && <span className="truncate">{schema?.label ?? t('values.unavailable_block', { type: it.type ?? '' })}</span>}
                <span className={`truncate ${blocks ? 'min-w-0 shrink-[8] font-normal text-slate-500' : ''}`}>{titleOf(it.data, schema?.item_title, at)}</span>
                {failed(at) && <span className="text-red-600">•</span>}
              </button>
              <button type="button" className="btn-icon" aria-label={say('form.move_up', 'form.move_block_up', at + 1)} disabled={field.readonly || at === 0} onClick={() => reshape(move(items, at, at - 1))}>
                ↑
              </button>
              <button
                type="button"
                className="btn-icon"
                aria-label={say('form.move_down', 'form.move_block_down', at + 1)}
                disabled={field.readonly || at === items.length - 1}
                onClick={() => reshape(move(items, at, at + 1))}
              >
                ↓
              </button>
              {blocks && schema && (
                <button
                  type="button"
                  className="btn-icon"
                  aria-label={t('form.duplicate_block', { n: at + 1 })}
                  title={t('form.duplicate_block', { n: at + 1 })}
                  disabled={field.readonly}
                  onClick={() => insert(at + 1, copyItem(field, it))}
                >
                  <Icon name="copy" />
                </button>
              )}
              <button type="button" className="btn-icon text-red-600" aria-label={say('form.remove_item', 'form.remove_block', at + 1)} disabled={field.readonly} onClick={() => reshape(items.filter((_, i) => i !== at))}>
                ✕
              </button>
            </div>
            {!schema && (
              <p className="p-3 text-sm text-slate-500" hidden={shut}>
                {t('form.block_unavailable')}
              </p>
            )}
            <fieldset className="grid gap-x-3 gap-y-2 p-3 sm:grid-cols-2" disabled={field.readonly} hidden={shut || !schema}>
              {schema?.items?.map((part) => {
                const own = errorKey(path, at, part.key);
                // Where the field is: under its list, and for a block its type.
                const below = blocks ? `${schema.key}.${part.key}` : part.key;
                const message = errors[own];
                const wide = ['textarea', 'markdown', 'code', 'rich_text', 'repeater', 'blocks'].includes(part.kind);
                const id = `${controlId}.${it.id}.${part.key}`;
                const held = it.data[part.key];
                const saved = savedUrl && partUrl(savedUrl, below);
                return (
                  <div key={part.key} className={`min-w-0 ${wide ? 'sm:col-span-2' : ''}`}>
                    <div className="mb-0.5 text-xs font-medium text-slate-600">
                      <FieldCaption field={part} htmlFor={id} required={part.required} />
                    </div>
                    <fieldset className="contents" disabled={part.readonly}>
                    <Input
                      field={part}
                      controlId={id}
                      record={it.data}
                      value={held}
                      onChange={(v) => edit(it.id, part.key, v)}
                      choicesUrl={choicesUrl && partUrl(choicesUrl, below)}
                      uploadUrl={uploadUrl && partUrl(uploadUrl, below)}
                      uploadRecord={uploadRecord}
                      // A single file is asked for by its path, since each item has one.
                      savedUrl={saved && part.kind === 'file' ? `${saved}?${new URLSearchParams({ path: String(held) })}` : saved}
                      errors={errors}
                      path={own}
                      onReshape={onReshape}
                      onBusy={onBusy}
                      onError={onError}
                    />
                    </fieldset>
                    <FieldHelp field={part} />
                    {message && <p className="mt-0.5 text-xs text-red-600">{message}</p>}
                  </div>
                );
              })}
            </fieldset>
          </div>
        );
        return (
          <Fragment key={it.id}>
            {blocks && !field.readonly && <BlockMenu compact blocks={blocks} label={t('form.insert_block', { n: at + 1 })} onPick={addBlock(at)} />}
            {drawn}
          </Fragment>
        );
      })}
      {!field.readonly &&
        (blocks ? (
          <BlockMenu blocks={blocks} label={t('form.add_block')} onPick={addBlock(items.length)} />
        ) : (
          <button type="button" className="btn" onClick={() => reshape([...items, blankItem(field.items ?? [])])}>
            {t('form.add_item')}
          </button>
        ))}
    </div>
  );
}
