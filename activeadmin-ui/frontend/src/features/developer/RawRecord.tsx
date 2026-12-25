import { t } from '../../lib/i18n';
import CopyButton from './CopyButton';
import { useLoaded } from './useLoaded';

/** The JSON is shown as the server wrote it: parsing it would round large numbers. */
export default function RawRecord({ url, onError }: { url: string; onError: (error: unknown) => void }) {
  const { data, error } = useLoaded<{ json: string; masked: string[] }>(url, onError);
  if (error) return <p role="alert" className="card p-4 text-sm text-red-700">{error.message}</p>;
  if (!data) return <p role="status" className="text-sm text-slate-600">{t('app.loading')}</p>;
  return (
    <div className="card space-y-3 p-4">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <p className="min-w-0 text-sm text-slate-600">{t('developer.raw_intro')}</p>
        <CopyButton text={data.json} label={t('developer.copy_json')} />
      </div>
      {data.masked.length > 0 && (
        <p className="text-sm wrap-anywhere text-slate-600">{t('developer.masked', { names: data.masked.join(', ') })}</p>
      )}
      <pre tabIndex={0} role="region" aria-label={t('developer.raw_label')} dir="ltr"
        className="max-h-[70vh] overflow-auto rounded-md bg-slate-50 p-3 text-xs whitespace-pre-wrap wrap-anywhere">
        {data.json}
      </pre>
    </div>
  );
}
