// What the panel knows of an action running in the background.
import type { ActionFeedback } from '../api/api';

export type Job = {
  id: string;
  resource: string;
  action: string;
  label: string;
  status: 'running' | 'done' | 'cancelled' | 'failed';
  total: number;
  done: number;
  failed: number;
  failures: { batch: number; count: number; message: string }[];
  message: string | null;
  feedback?: ActionFeedback[];
  started_at: number;
  finished_at: number | null;
  /** A file it made, to fetch until it expires. */
  file: { name: string; expires_at: number } | null;
};

/** What a running job has got through, from 0 to 1; none if it has no records. */
export const fraction = (job: Pick<Job, 'total' | 'done' | 'failed'>) =>
  job.total > 0 ? Math.min(1, (job.done + job.failed) / job.total) : null;
