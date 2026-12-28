import { type ReactNode, useEffect, useState } from 'react';
import { ApiError, request, type Row } from '../../api/api';
import { t } from '../../lib/i18n';

type Props = {
  url: string;
  manual: boolean;
  render: (row: Row) => ReactNode;
  onError: (error: unknown) => void;
};

/** Mounted when the tab is selected and kept when another tab is opened. */
export default function LazyTab({ url, manual, render, onError }: Props) {
  const [attempt, setAttempt] = useState(manual ? 0 : 1);
  const [result, setResult] = useState<Row | Error>();
  useEffect(() => {
    if (!attempt) return;
    const controller = new AbortController();
    request<Row>(url, 'GET', undefined, { signal: controller.signal })
      .then((row) => { if (!controller.signal.aborted) setResult(row); })
      .catch((error: Error) => {
        if (controller.signal.aborted) return;
        if (error instanceof ApiError && error.status === 401) onError(error);
        setResult(error);
      });
    return () => controller.abort();
  }, [url, attempt]);

  const load = () => {
    setResult(undefined);
    setAttempt((current) => current + 1);
  };
  if (!attempt) return <div className="card"><button type="button" className="btn" onClick={load}>{t('record_tabs.load')}</button></div>;
  if (!result) return <p role="status" className="card text-sm text-slate-600">{t('record_tabs.loading')}</p>;
  if (result instanceof Error) {
    return (
      <div role="alert" className="card flex flex-wrap items-center gap-2 text-sm">
        <span>{t('record_tabs.failed')}</span>
        <button type="button" className="btn" onClick={load}>{t('actions.retry')}</button>
      </div>
    );
  }
  return render(result);
}
