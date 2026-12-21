import { apiPath } from '../lib/panelPath';
import { useEffect, useState } from 'react';
import { download } from '../api/api';
import { cancel, dismiss, fraction, refresh, useJobs, type Job } from '../lib/jobs';
import { t } from '../lib/i18n';
import { FeedbackMessages } from './Notice';

/** How one job stands, in words. */
function summary(job: Job) {
  const values = { label: job.label, failed: job.failed };
  if (job.status === 'running') return t('jobs.progress', { done: job.done + job.failed, total: job.total });
  if (job.status === 'failed') return t('jobs.failed', values);
  if (job.status === 'cancelled') return t('jobs.cancelled', values);
  return job.failed > 0 ? t('jobs.done_with_errors', values) : t('jobs.done', values);
}

function Row({ job, onError }: { job: Job; onError: (e: unknown) => void }) {
  const [stopping, setStopping] = useState(false);
  const running = job.status === 'running';
  const share = fraction(job);
  return (
    <li className="rounded-md bg-ink px-4 py-3 text-sm text-on-dark shadow-lg">
      <div className="flex items-center justify-between gap-4">
        <span className="font-medium">{job.label}</span>
        {running ? (
          <button
            type="button"
            className="cursor-pointer font-semibold text-[#a9d8c6] hover:underline disabled:opacity-60"
            disabled={stopping}
            onClick={() => {
              setStopping(true);
              cancel(job.id).catch(() => setStopping(false));
            }}
          >
            {stopping ? t('jobs.cancelling') : t('jobs.cancel')}
          </button>
        ) : (
          <button type="button" className="cursor-pointer font-semibold text-[#a9d8c6] hover:underline" onClick={() => dismiss(job.id)}>
            {t('jobs.dismiss')}
          </button>
        )}
      </div>
      <p className="mt-1 text-[#cbd5e1]">{summary(job)}</p>
      {job.file && (
        <p className="mt-1 flex items-center justify-between gap-4">
          <button
            type="button"
            className="cursor-pointer font-semibold text-[#a9d8c6] hover:underline"
            onClick={() => download(apiPath(`jobs/${job.id}/file`), job.file!.name).catch(onError)}
          >
            {t('jobs.download')}
          </button>
          <span className="text-xs text-slate-400">{t('jobs.expires', { time: new Date(job.file.expires_at * 1000).toLocaleTimeString() })}</span>
        </p>
      )}
      {running && (
        <div
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={share === null ? undefined : Math.round(share * 100)}
          aria-label={job.label}
          className="mt-2 h-1.5 overflow-hidden rounded bg-[#334155]"
        >
          <div className={`h-full bg-brand-200 ${share === null ? 'w-1/3 animate-pulse' : ''}`} style={share === null ? undefined : { width: `${share * 100}%` }} />
        </div>
      )}
      {!!job.feedback?.length && (
        <div className="mt-2 max-h-40 overflow-auto"><FeedbackMessages feedback={job.feedback} /></div>
      )}
      {job.failures.length > 0 && (
        <ul className="mt-2 max-h-32 list-disc space-y-1 overflow-auto pl-5 text-red-300">
          {job.failures.map((f) => (
            <li key={f.batch}>{t('jobs.batch_failed', { batch: f.batch, count: f.count, message: f.message })}</li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** What runs in the background, how far it has got, and the way to stop it. */
export default function JobsPanel({ onError }: { onError: (e: unknown) => void }) {
  const jobs = useJobs();
  // Whatever was running when the page opened.
  useEffect(() => void refresh(), []);
  if (!jobs.length) return null;
  return (
    <section aria-label={t('jobs.title')} className="print:hidden fixed bottom-4 right-4 z-40 w-[calc(100%-2rem)] max-w-sm">
      <ul className="flex flex-col gap-2">
        {jobs.map((job) => (
          <Row key={job.id} job={job} onError={onError} />
        ))}
      </ul>
    </section>
  );
}
