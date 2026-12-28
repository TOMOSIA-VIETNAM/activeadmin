import { type FormEvent, type KeyboardEvent, type MouseEvent, useEffect, useRef, useState } from 'react';
import { ApiError, endpoint, type Field, request, type Resource, type Row, shortId } from '../../api/api';
import { Input, Value } from '../../fields';
import { t } from '../../lib/i18n';
import { columnData } from './layout';

type Props = {
  resource: Resource;
  field: Field;
  row: Row;
  /** Called after saving, or on finding the record changed meanwhile. */
  onSaved: () => void;
  onError: (e: unknown) => void;
  as?: 'td' | 'div';
  className?: string;
};

/** A list value that can be edited in place. */
export default function InlineCell({ resource, field, row, onSaved, onError, as: Cell = 'td', className = '' }: Props) {
  const card = Cell === 'div';
  const attributes = card ? {} : columnData(field);
  const [editing, setEditing] = useState(false);
  const [value, setValue] = useState<unknown>();
  const [error, setError] = useState('');
  // The record as it was when the cell was opened. The list may reload while
  // it's open, and saving over what that brings in must not go unsaid.
  const [seen, setSeen] = useState<{ value: unknown; version: unknown }>();
  const [saving, setSaving] = useState(false);
  const input = useRef<HTMLDivElement>(null);
  const pencil = useRef<HTMLButtonElement>(null);
  // Whether to put the keyboard back where it was once the editor is gone.
  const refocus = useRef(false);
  const toggle = field.kind === 'boolean' && !field.component;

  useEffect(() => {
    const box = input.current;
    if (!editing || !box) return;
    const focus = () => {
      const control = box.querySelector<HTMLElement>('input:enabled, select:enabled, textarea:enabled, button:enabled');
      control?.focus();
      return control !== null;
    };
    if (focus()) return;
    // A dropdown is disabled until its choices arrive.
    const watch = new MutationObserver(() => focus() && watch.disconnect());
    watch.observe(box, { subtree: true, childList: true, attributes: true });
    return () => watch.disconnect();
  }, [editing]);

  useEffect(() => {
    if (editing || !refocus.current) return;
    refocus.current = false;
    pencil.current?.focus();
  }, [editing]);

  const open = () => {
    setValue(row[field.key]);
    setSeen({ value: row[field.key], version: row._version });
    setError('');
    setEditing(true);
  };

  const close = () => {
    // Unless they've since gone to type somewhere else.
    const at = document.activeElement;
    refocus.current = at === document.body || !!input.current?.parentElement?.contains(at);
    setEditing(false);
    setError('');
  };

  const save = (next: unknown) => {
    if (saving) return;
    const was = editing && seen ? seen : { value: row[field.key], version: row._version };
    // Nothing to save, and nothing to put in the history.
    if (String(next ?? '') === String(was.value ?? '')) return close();
    setSaving(true);
    setError('');
    const body: Record<string, unknown> = { [field.key]: next ?? null };
    if (was.version !== undefined) body._version = was.version;
    request(endpoint(resource, row.id), 'PATCH', body)
      .then(() => {
        close();
        onSaved();
      })
      .catch((e) => {
        if (!(e instanceof ApiError) || e.status === 401) return onError(e);
        setError(e.fields[field.key] ?? e.message);
        if (e.status !== 409) return;
        // Changed by someone else: they've been told, so asking again saves
        // over the record as it is now.
        onSaved();
        return request<Row>(endpoint(resource, row.id))
          .then((theirs) => setSeen((was) => was && { ...was, version: theirs._version }))
          .catch(onError);
      })
      .finally(() => setSaving(false));
  };

  const alert = error && (
    <p role="alert" className="mt-1 whitespace-normal text-xs text-red-600">{error}</p>
  );

  if (toggle) {
    return (
      <Cell {...attributes} data-row-control className={`${className} ${card ? '' : 'px-3 py-1.5'}`}>
        <input
          type="checkbox"
          role="switch"
          className={field.toggle ? 'switch' : 'checkbox cursor-pointer'}
          aria-label={t('list.edit_cell', { field: field.label, id: shortId(row.id) })}
          checked={row[field.key] === true}
          aria-busy={saving}
          onChange={(e) => save(e.target.checked)}
        />
        {alert}
      </Cell>
    );
  }

  if (!editing) {
    // A link in the cell still goes where it points.
    const click = (event: MouseEvent) => {
      if (!(event.target as Element).closest('a, button')) open();
    };
    const placement = card ? undefined : field.align ?? (field.kind === 'number' || field.kind === 'money' ? 'right' : undefined);
    const items = placement === 'right' ? 'flex-row-reverse' : placement === 'center' ? 'justify-center' : '';
    return (
      <Cell {...attributes} data-row-control className={`${className} group cursor-pointer ${card ? 'min-w-0' : 'max-w-xs px-3 py-1.5'}`} onClick={click}>
        <div className={`flex items-center gap-2 ${items}`}>
          <span className={`min-w-0 ${card ? 'wrap-anywhere' : 'truncate'}`}>
            <Value field={field} row={row} recordUrl={endpoint(resource, row.id)} copy={card ? 'detail' : 'table'} />
          </span>
          {/* The way in from the keyboard. */}
          <button
            ref={pencil}
            type="button"
            className={`cursor-pointer text-slate-500 hover:text-brand-600 ${card ? 'btn-icon shrink-0' : 'opacity-0 focus-visible:opacity-100 group-hover:opacity-100'}`}
            aria-label={t('list.edit_cell', { field: field.label, id: shortId(row.id) })}
            onClick={open}
          >
            ✎
          </button>
        </div>
      </Cell>
    );
  }

  const submit = (event: FormEvent) => {
    event.preventDefault();
    save(value);
  };

  const key = (event: KeyboardEvent) => {
    // A record picker takes Enter and Esc for itself while its list is open.
    if (event.defaultPrevented) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'Enter' && !(event.target as Element).closest('button')) {
      // A dropdown wouldn't send the form by itself.
      event.preventDefault();
      save(value);
    }
  };

  return (
    <Cell {...attributes} className={`${className} ${card ? 'min-w-0' : 'min-w-64 px-3 py-0.5'}`}>
      <form data-inline-editing onSubmit={submit} onKeyDown={key} noValidate className="flex items-center gap-1">
        <div ref={input} className="min-w-0 flex-1">
          <Input
            field={field}
            record={row}
            value={value}
            onChange={setValue}
            choicesUrl={`${endpoint(resource)}/options/${field.key}?record=${encodeURIComponent(row.id)}`}
            uploadUrl=""
            onError={onError}
          />
        </div>
        <button type="submit" className={`${card ? 'btn-icon shrink-0' : 'cursor-pointer px-1'} text-emerald-700`} aria-label={t('actions.save')} disabled={saving}>✓</button>
        <button type="button" className={`${card ? 'btn-icon shrink-0' : 'cursor-pointer px-1'} text-slate-500`} aria-label={t('actions.cancel')} onClick={close}>✕</button>
      </form>
      {alert}
    </Cell>
  );
}
