import { useId, useState } from 'react';
import { ApiError, endpoint, request, type Resource } from '../../api/api';
import Dialog from '../../components/Dialog';
import FieldError from '../../components/FieldError';
import { t } from '../../lib/i18n';

type Mapping = (string | null)[];
type Problem = { line: number; message: string };
export type Preview = {
  headers: string[];
  fields: { key: string; label: string }[];
  mapping: Mapping;
  token: string | null;
  rows: number;
  sample: { line: number; cells: string[] }[];
  errors: Problem[];
};
type Result = { created: number; errors: Problem[] };

export default function ImportDialog({ resource, onClose, onCreated, onError }: {
  resource: Resource;
  onClose: () => void;
  onCreated: () => void;
  onError: (error: unknown) => void;
}) {
  const base = `${endpoint(resource)}/import`;
  const fileInput = useId();
  const [csv, setCsv] = useState<string>();
  const [preview, setPreview] = useState<Preview>();
  const [result, setResult] = useState<Result>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const confirmed = !!preview?.token;

  const chooseFile = async (file?: File) => {
    setCsv(undefined);
    setPreview(undefined);
    setError(undefined);
    if (!file) return;
    setBusy(true);
    try {
      if (file.size > 256 * 1024) {
        setError(t('csv_import.too_large'));
        return;
      }
      const bytes = await file.arrayBuffer();
      setCsv(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
    } catch {
      setError(t('csv_import.file_error'));
    } finally {
      setBusy(false);
    }
  };

  const advance = async () => {
    if (csv === undefined || busy || result) return;
    setError(undefined);
    setBusy(true);
    try {
      if (preview?.token) {
        const complete = await request<Result>(base, 'POST', { csv, mapping: preview.mapping, token: preview.token });
        setResult(complete);
        if (complete.created > 0) onCreated();
      } else {
        const next = await request<Preview>(`${base}/preview`, 'POST', { csv, mapping: preview?.mapping });
        setPreview(next);
        if (next.mapping.every((key) => key === null)) setError(t('csv_import.choose_mapping'));
      }
    } catch (error) {
      setPreview((current) => current && { ...current, token: null });
      if (error instanceof ApiError && error.status !== 401) setError(error.message);
      else onError(error);
    } finally {
      setBusy(false);
    }
  };

  const errors = result?.errors ?? preview?.errors ?? [];
  return (
    <Dialog title={t('csv_import.title')} wide preventCancel={busy}
      submit={result ? undefined : t(confirmed ? 'csv_import.confirm' : 'csv_import.preview')}
      submitDisabled={busy || csv === undefined} onSubmit={() => void advance()}
      onCancel={() => { if (!busy) onClose(); }}>
      {result ? (
        <p role="status" className="font-medium">{t('csv_import.created', { count: result.created })}</p>
      ) : (
        <>
          <div className="space-y-1">
            <label className="block font-medium" htmlFor={fileInput}>{t('csv_import.file')}</label>
            <input type="file" id={fileInput} accept=".csv,text/csv" disabled={busy}
              className="block w-full text-sm text-slate-600 file:me-3 file:min-h-8 file:cursor-pointer file:rounded-md file:border file:border-slate-300 file:bg-white file:px-3 file:py-1 file:text-sm file:font-medium file:text-slate-700 hover:file:bg-slate-50 disabled:opacity-60 disabled:file:cursor-default pointer-coarse:file:min-h-10"
              onChange={(event) => void chooseFile(event.currentTarget.files?.[0])} />
          </div>
          {preview && (
            <>
              <p role="status" className="font-medium">{t('csv_import.rows', { count: preview.rows })}</p>
              <div className="max-h-48 space-y-2 overflow-y-auto">
                {preview.headers.map((header, index) => (
                  <label key={index} className="flex items-center justify-between gap-3">
                    <span className="wrap-anywhere">{header}</span>
                    <select disabled={busy} className="input w-1/2" value={preview.mapping[index] ?? ''}
                      onChange={(event) => {
                        const chosen = event.currentTarget.value || null;
                        setError(undefined);
                        setPreview((current) => current && {
                          ...current, token: null, errors: [],
                          mapping: current.mapping.map((key, column) => column === index ? chosen : key),
                        });
                      }}>
                      <option value="">{t('csv_import.ignore')}</option>
                      {preview.fields.map(({ key, label }) => (
                        <option key={key} value={key} disabled={preview.mapping.some((used, column) => used === key && column !== index)}>
                          {label}
                        </option>
                      ))}
                    </select>
                  </label>
                ))}
              </div>
              <div className="overflow-x-auto">
                <table className="w-full text-start">
                  <thead><tr>{preview.headers.map((header, index) => (
                    <th className="max-w-40 truncate px-2 py-1 text-start" key={index} scope="col">{header}</th>
                  ))}</tr></thead>
                  <tbody>{preview.sample.map(({ line, cells }) => (
                    <tr key={line}>{cells.map((cell, index) => (
                      <td className="max-w-40 truncate border-t border-slate-200 px-2 py-1" key={index}>{cell}</td>
                    ))}</tr>
                  ))}</tbody>
                </table>
              </div>
            </>
          )}
        </>
      )}
      <FieldError message={error} />
      {errors.length > 0 && (
        <ul className="max-h-44 space-y-1 overflow-y-auto text-rose-700">
          {errors.map(({ line, message }) => <li key={line}>
            <span className="font-medium">{t('csv_import.line', { line })}</span> {message}
          </li>)}
        </ul>
      )}
    </Dialog>
  );
}
