import { useEffect, useEffectEvent, useRef, useState, type FormEvent } from 'react';
import { ApiError, request, type Field, type Page } from '../api/api';
import FieldError from '../components/FieldError';
import Notice from '../components/Notice';
import { Input } from '../fields';
import { FieldCaption, FieldHelp } from '../fields/widgets/FieldHints';
import { t } from '../lib/i18n';
import { apiPath } from '../lib/panelPath';

export default function PageForm({ page, record, onError }: {
  page: Page;
  record: string | null;
  onError: (error: unknown) => void;
}) {
  const path = apiPath(`pages/${page.key}/form`);
  const url = record === null ? path : `${path}?${new URLSearchParams({ record })}`;
  const [fields, setFields] = useState<Field[]>();
  const [values, setValues] = useState<Record<string, unknown>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [failed, setFailed] = useState(false);
  const [message, setMessage] = useState('');
  const [saving, setSaving] = useState(false);
  const submitting = useRef(false);
  const report = useEffectEvent(onError);

  useEffect(() => {
    const controller = new AbortController();
    request<{ fields: Field[] }>(url, 'GET', undefined, { signal: controller.signal }).then(
      ({ fields }) => {
        if (controller.signal.aborted) return;
        setValues(Object.fromEntries(fields.map((field) => [field.key, field.default])));
        setFields(fields);
      },
      (error: unknown) => {
        if (controller.signal.aborted) return;
        setFailed(true);
        if (error instanceof ApiError && error.status === 401) report(error);
      },
    );
    return () => controller.abort();
  }, [url]);

  if (failed) return <p role="alert" className="text-rose-700">{t('errors.page_failed')}</p>;
  if (!fields) return <p role="status" className="text-slate-600">{t('app.loading')}</p>;
  const editable = fields.filter((field) => !field.readonly);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (submitting.current || editable.length === 0) return;
    submitting.current = true;
    setSaving(true);
    setErrors({});
    setMessage('');
    try {
      const input = Object.fromEntries(editable.map((field) => [field.key, values[field.key]]));
      const result = await request<{ message: string }>(url, 'POST', input);
      setMessage(result.message);
    } catch (error) {
      if (error instanceof ApiError && error.status === 422 && Object.keys(error.fields).length) {
        setErrors(error.fields);
      } else {
        onError(error);
      }
    } finally {
      submitting.current = false;
      setSaving(false);
    }
  };

  return (
    <form className="card max-w-2xl p-4" onSubmit={submit} noValidate aria-busy={saving}>
      {message && <Notice message={message} />}
      <fieldset className="space-y-4" disabled={saving}>
        {fields.map((field) => (
          <div key={field.key}>
            <div className="mb-1 font-medium text-slate-700">
              <FieldCaption field={field} htmlFor={field.key} required={field.required} />
            </div>
            <Input field={field} value={values[field.key]} record={values} choicesUrl="" uploadUrl=""
              onChange={(value) => setValues((current) => ({ ...current, [field.key]: value }))}
              onError={onError} />
            <FieldHelp field={field} />
            <FieldError message={errors[field.key]} />
          </div>
        ))}
        {editable.length > 0
          ? <button type="submit" className="btn-primary">{t('page_form.submit')}</button>
          : <p role="status" className="text-slate-600">{t('page_form.no_fields')}</p>}
      </fieldset>
    </form>
  );
}
