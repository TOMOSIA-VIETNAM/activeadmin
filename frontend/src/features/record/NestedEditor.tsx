import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { endpoint, request, type Field, type Resource, type Row, titleOf } from '../../api/api';
import FieldError from '../../components/FieldError';
import { Input, Value } from '../../fields';
import { clearDependents } from '../../fields/values/depends';
import { FieldCaption, FieldHelp } from '../../fields/widgets/FieldHints';
import { t } from '../../lib/i18n';

type Values = Record<string, unknown>;
type Child = { key: string; stored?: Row; values: Values; removed?: boolean };
type Group = {
  key: string;
  foreignKey: string;
  resource: Resource;
  limit: number;
  rows: Child[];
  more?: boolean;
  canCreate: boolean;
  canDestroy: boolean;
};
type SentRow = { id?: Row['id']; values?: Values; delete?: boolean };
type SentGroup = { resource: string; key: string; rows: SentRow[] };
type Errors = Record<string, string>;

const fieldsOf = (group: Group, row?: Row) =>
  group.resource.fields.filter((field) => field.key !== group.foreignKey && !field.readonly
    && field.on_form && (!field.through || row) && !row?._hidden?.includes(field.key));
const canAddRow = (group: Group, rows = group.rows) => rows.filter((row) => !row.removed).length < group.limit;

function editable(fields: Field[], row?: Row): Values {
  return Object.fromEntries(fields.flatMap((field) => {
    const value = row ? row[field.key] : field.default;
    if (value === undefined || (!row && value === null)) return [];
    return [[field.key, field.kind === 'json' ? (value === null ? '' : JSON.stringify(value, null, 2)) : value]];
  }));
}

function changes(group: Group, child: Child): SentRow | undefined {
  if (child.removed) return { id: child.stored!.id, delete: true };
  if (!child.stored) return { values: child.values };
  const stored = child.stored;
  const fields = fieldsOf(group, stored).filter((field) => !field.derivation && !stored._locked?.includes(field.key));
  const before = editable(fields, stored);
  const values = Object.fromEntries(fields.flatMap(({ key }) =>
    JSON.stringify(before[key]) === JSON.stringify(child.values[key]) ? [] : [[key, child.values[key]]]));
  if (!Object.keys(values).length) return undefined;
  return { id: stored.id, values: { ...values, _version: stored._version } };
}

export function useNestedForms(resource: Resource, resources: Resource[], id: string | undefined, onError: (error: unknown) => void) {
  const [groups, setGroups] = useState<Group[]>(() => resource.has_many.flatMap((relation) => {
    const target = resources.find((other) => other.name === relation.resource);
    if (!relation.nested || !target) return [];
    return [{
      key: `${relation.resource}.${relation.key}`, foreignKey: relation.key,
      resource: target, limit: relation.nested.limit, rows: [],
      canCreate: relation.can?.create !== false,
      canDestroy: relation.can?.destroy !== false,
    }];
  }));
  const [loading, setLoading] = useState(Boolean(id && groups.length));
  const [failed, setFailed] = useState(false);
  const [reload, setReload] = useState(0);
  const [errors, setErrors] = useState<Errors>({});
  const nextKey = useRef(0);
  const report = useEffectEvent(onError);
  const loadRelated = useEffectEvent(async () => Promise.all(groups.map(async (group) => {
    const path = `${endpoint(resource, id)}/has_many/${group.resource.name}/${group.foreignKey}/nested`;
    const result = await request<{ rows: Row[]; more: boolean }>(path);
    return { ...group, more: result.more, rows: result.rows.map((stored) => ({
      key: String(stored.id), stored, values: editable(fieldsOf(group, stored), stored),
    })) };
  })));

  useEffect(() => {
    if (!id || !groups.length) return;
    let stale = false;
    setLoading(true);
    setFailed(false);
    loadRelated().then((result) => {
      if (!stale) setGroups(result);
    }, (error) => {
      if (!stale) {
        setFailed(true);
        report(error);
      }
    }).finally(() => {
      if (!stale) setLoading(false);
    });
    return () => { stale = true; };
  }, [id, reload]);

  const change = (group: Group, rows: (current: Child[]) => Child[]) =>
    setGroups((current) => current.map((item) => item.key === group.key ? { ...item, rows: rows(item.rows) } : item));
  const add = (group: Group) => {
    const row = { key: `new-${++nextKey.current}`, values: editable(fieldsOf(group)) };
    change(group, (current) => canAddRow(group, current) ? [...current, row] : current);
  };
  const payload: SentGroup[] = [];
  const paths: Record<string, string> = {};
  for (const group of groups) {
    const rows: SentRow[] = [];
    paths[`_nested.${payload.length}`] = group.key;
    for (const row of group.rows) {
      const changed = changes(group, row);
      if (changed) {
        paths[`_nested.${payload.length}.${rows.length}`] = `${group.key}.${row.key}`;
        rows.push(changed);
      }
    }
    if (rows.length) payload.push({ resource: group.resource.name, key: group.foreignKey, rows });
  }
  const showErrors = (errors: Errors) => {
    const displayed: Errors = {};
    const other: Errors = {};
    for (const [path, message] of Object.entries(errors)) {
      const [, group, row, ...field] = path.split('.');
      const key = paths[`_nested.${group}${row === undefined ? '' : `.${row}`}`];
      if (path.startsWith('_nested.') && key) {
        displayed[field.length ? `${key}.${field.join('.')}` : key] = message;
      } else {
        other[path] = message;
      }
    }
    setErrors(displayed);
    return other;
  };
  return {
    groups, blocked: loading || failed, loading, failed, retry: () => setReload((current) => current + 1),
    add, change, payload, errors, showErrors,
  };
}

export function NestedEditors({ state, saving, onBusy, onError }: {
  state: ReturnType<typeof useNestedForms>;
  saving: boolean;
  onBusy: (busy: boolean) => void;
  onError: (error: unknown) => void;
}) {
  if (state.loading) return <p role="status">{t('app.loading')}</p>;
  if (state.failed) return <button type="button" className="btn" onClick={state.retry}>{t('actions.retry')}</button>;
  return state.groups.map((group) => (
    <fieldset key={group.key} disabled={saving} className="card space-y-3 p-4">
      <legend className="px-2 font-semibold">{group.resource.label}</legend>
      <FieldError message={state.errors[group.key]} />
      {group.more && <p className="text-sm text-slate-600">{t('nested.more', { limit: group.limit })}</p>}
      {group.rows.map((row) => <ChildRow key={row.key}
        {...{ group, row, onBusy, onError }}
        errors={state.errors}
        update={(next) => state.change(group, (rows) => rows.map((current) => current.key === row.key ? next(current) : current))}
        remove={() => state.change(group, (rows) => row.stored
          ? rows.map((current) => current.key === row.key ? { ...current, removed: !current.removed } : current)
          : rows.filter((current) => current.key !== row.key))}
      />)}
      {group.resource.can.create && group.canCreate && !group.more && canAddRow(group) && (
        <button type="button" className="btn" onClick={() => state.add(group)}>
          {t('nested.add', { resource: group.resource.label })}
        </button>
      )}
    </fieldset>
  ));
}

function ChildRow({ group, row, errors, update, remove, onBusy, onError }: {
  group: Group; row: Child; errors: Errors; update: (apply: (row: Child) => Child) => void; remove: () => void;
  onBusy: (busy: boolean) => void; onError: (error: unknown) => void;
}) {
  const prefix = `${group.key}.${row.key}`;
  const shown = fieldsOf(group, row.stored).filter((field) => !field.derivation && field.kind !== 'hidden');
  const stored = row.stored;
  const allowed = stored?._can ?? group.resource.can;
  const editable = !stored || (allowed.update && !stored._held_by);
  const removable = !stored || (allowed.delete && group.canDestroy && !stored._held_by);
  const recordUrl = endpoint(group.resource, stored?.id);
  const localErrors = Object.fromEntries(Object.entries(errors).flatMap(([key, message]) =>
    key.startsWith(`${prefix}.`) ? [[key.slice(prefix.length + 1), message]] : []));
  return (
    <div className="space-y-3 rounded-md border border-slate-200 p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="font-medium">{stored ? titleOf(group.resource, stored.id, stored) : t('nested.new')}</p>
        {removable && <button type="button" className="btn" onClick={remove}>
          {t(row.removed ? 'nested.undo' : 'nested.remove')}
        </button>}
      </div>
      <FieldError message={errors[prefix]} />
      {Object.entries(localErrors).filter(([key]) => !shown.some((field) => key === field.key || key.startsWith(`${field.key}.`)))
        .map(([key, message]) => <FieldError key={key} message={message} />)}
      {row.removed ? <p className="text-sm text-slate-600">{t('nested.pending_delete')}</p> : (
        <div className="grid gap-3 sm:grid-cols-2">
          {shown.map((field) => {
            const locked = !editable || stored?._locked?.includes(field.key);
            const inputId = `nested-${prefix}-${field.key}`;
            const fieldErrors = Object.fromEntries(Object.entries(localErrors).flatMap(([key, message]) =>
              key === field.key || key.startsWith(`${field.key}.`) ? [[inputId + key.slice(field.key.length), message]] : []));
            return <div key={field.key} className="min-w-0 space-y-1">
              <div className="text-sm font-medium">
                <FieldCaption field={field} htmlFor={locked ? undefined : inputId} required={field.required && !locked} />
              </div>
              {locked && stored ? <Value field={field} row={stored} recordUrl={recordUrl} /> : (
                <Input field={{ ...field, key: inputId }}
                  value={row.values[field.key]} record={row.values}
                  onChange={(value) => update((current) => ({
                    ...current,
                    values: clearDependents(shown, { ...current.values, [field.key]: value }, field.key),
                  }))}
                  choicesUrl={`${endpoint(group.resource)}/options/${encodeURIComponent(field.key)}${stored ? `?record=${encodeURIComponent(stored.id)}` : ''}`}
                  uploadUrl={`${endpoint(group.resource)}/uploads/${encodeURIComponent(field.key)}`}
                  uploadRecord={stored?.id}
                  savedUrl={stored ? `${recordUrl}/files/${encodeURIComponent(field.key)}` : undefined}
                  errors={fieldErrors} onBusy={onBusy} onError={onError}
                />
              )}
              <FieldHelp field={field} />
              <FieldError message={localErrors[field.key]} />
            </div>;
          })}
        </div>
      )}
    </div>
  );
}
