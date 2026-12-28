import Icon from '../../components/Icon';
import { useState } from 'react';
import { ApiError, endpoint, type Id, request, type Resource, shortId } from '../../api/api';
import Dialog from '../../components/Dialog';
import FieldError from '../../components/FieldError';
import { Input } from '../../fields';
import { t } from '../../lib/i18n';

type Props = {
  resource: Resource;
  /** The records to change. */
  ids: Id[];
  /** Called after saving, with what to say about it. */
  onDone: (message: string) => void;
  onError: (e: unknown) => void;
};

/** A button that changes the same fields on every selected record. */
export default function BulkEdit({ resource, ids, onDone, onError }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="btn" disabled={ids.length === 0} onClick={() => setOpen(true)}>
        <Icon name="edit" />
        {t('actions.edit')}
      </button>
      {open && ids.length > 0 && (
        <BulkForm
          resource={resource}
          ids={ids}
          onDone={(message) => {
            setOpen(false);
            onDone(message);
          }}
          onCancel={() => setOpen(false)}
          onError={onError}
        />
      )}
    </>
  );
}

export type Result = { saved: number; failed: { id: Id; message: string }[] };

function BulkForm({ resource, ids, onDone, onCancel, onError }: Props & { onCancel: () => void }) {
  const fields = resource.fields.filter((f) => resource.bulk.includes(f.key));
  const [values, setValues] = useState<Record<string, unknown>>({});
  // Only the ticked fields change; the others are left as each record has them.
  const [ticked, setTicked] = useState<string[]>([]);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const tick = (key: string, on: boolean) =>
    setTicked((keys) => (on ? [...keys.filter((k) => k !== key), key] : keys.filter((k) => k !== key)));

  const submit = () => {
    setErrors({});
    setSaving(true);
    const changes = Object.fromEntries(
      fields
        .filter((f) => ticked.includes(f.key))
        .map((f) => [f.key, values[f.key] ?? (f.kind === 'boolean' ? false : null)]),
    );
    request<Result>(`${endpoint(resource)}/bulk`, 'POST', { ids, changes })
      .then(({ saved, failed }) => {
        const reasons = failed.map((f) => `#${shortId(f.id)}: ${f.message}`).join('; ');
        const said = t('bulk.saved', { count: saved });
        onDone(failed.length ? `${said} ${t('bulk.failed', { count: failed.length, reasons })}` : said);
      })
      .catch((e) => {
        if (e instanceof ApiError && e.status === 422 && Object.keys(e.fields).length > 0) setErrors(e.fields);
        else onError(e);
      })
      .finally(() => setSaving(false));
  };

  return (
    <Dialog
      title={t('bulk.title', { count: ids.length })}
      submit={t('actions.save')}
      submitDisabled={saving || ticked.length === 0}
      onSubmit={submit}
      onCancel={onCancel}
    >
      <p className="text-slate-500">{t('bulk.hint')}</p>
      {fields.map((f) => (
        <div key={f.key}>
          <label className="mb-1 flex items-center gap-2 font-medium text-slate-700">
            <input
              type="checkbox"
              className="checkbox"
              checked={ticked.includes(f.key)}
              onChange={(e) => tick(f.key, e.target.checked)}
            />
            {f.label}
          </label>
          <div className={ticked.includes(f.key) ? '' : 'opacity-50'}>
            {f.kind === 'boolean' ? (
              <select
                className="input"
                aria-label={f.label}
                value={String(values[f.key] ?? false)}
                onChange={(e) => {
                  setValues((c) => ({ ...c, [f.key]: e.target.value === 'true' }));
                  tick(f.key, true);
                }}
              >
                <option value="true">{t('values.true_label')}</option>
                <option value="false">{t('values.false_label')}</option>
              </select>
            ) : (
              <Input
                field={f}
                value={values[f.key]}
                onChange={(v) => {
                  setValues((c) => ({ ...c, [f.key]: v }));
                  tick(f.key, true);
                }}
                choicesUrl={`${endpoint(resource)}/options/${f.key}`}
                uploadUrl=""
                onError={onError}
              />
            )}
          </div>
          <FieldError message={errors[f.key]} />
        </div>
      ))}
    </Dialog>
  );
}
