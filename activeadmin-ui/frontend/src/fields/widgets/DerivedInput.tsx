import { useEffect, useState } from 'react';
import { ApiError, type Field, request, type Row } from '../../api/api';
import { t } from '../../lib/i18n';

type Preview = { input: string; value?: string; failed?: boolean };

export default function DerivedInput({ field, controlId = field.key, source, value, saved, url, onError }: {
  field: Field;
  controlId?: string;
  source?: Field;
  value: unknown;
  saved?: Row;
  url: string;
  onError: (error: unknown) => void;
}) {
  const input = typeof value === 'string' ? value : '';
  const alreadySaved = !!saved && !!source && String(saved[source.key] ?? '') === input;
  const shouldPreview = !!source && !!input.trim() && !alreadySaved;
  const [preview, setPreview] = useState<Preview>();
  const record = saved?.id;

  useEffect(() => {
    if (!shouldPreview) return;
    let stale = false;
    const timer = setTimeout(() => {
      request<{ value: string | null }>(url, 'POST', {
        record: record === undefined ? undefined : String(record),
        value: input,
      }).then((result) => {
        if (!stale) setPreview({ input, value: result.value ?? '' });
      }).catch((error: unknown) => {
        if (stale) return;
        if (error instanceof ApiError && error.status === 401) onError(error);
        setPreview({ input, failed: true });
      });
    }, 250);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [input, record, shouldPreview, url, onError]);

  const found = preview?.input === input ? preview : undefined;
  const text = alreadySaved ? String(saved?.[field.key] ?? '') : shouldPreview ? found?.value ?? '' : '';
  const status = shouldPreview && (!found || found.failed)
    ? t(found?.failed ? 'form.derive_failed' : 'form.deriving')
    : '';
  return (
    <>
      <input id={controlId} className="input" value={text} readOnly />
      {source && <p className="mt-1 text-sm text-slate-500">{t('form.derived_from', { field: source.label })}</p>}
      <p role="status" className={status ? 'mt-1 text-sm text-slate-500' : 'sr-only'}>{status}</p>
    </>
  );
}
