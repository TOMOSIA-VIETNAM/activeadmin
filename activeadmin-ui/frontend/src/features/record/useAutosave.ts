import { useEffect, useRef, useState } from 'react';
import { ApiError, request, type Row } from '../../api/api';
import { SIGNED_IN_AGAIN } from '../../app/route';
import { timeText } from '../../lib/datetime';
import { locale, t } from '../../lib/i18n';
import { newSession, retryAfter } from './autosave';

type Values = Record<string, unknown>;
type Status = { state: 'idle' | 'saving' | 'paused' } | { state: 'saved'; at: Date } | { state: 'failed'; reason: string };

type Props = {
  url: string;
  /** Milliseconds after the last change; nothing is saved without it. */
  after?: number;
  /** The fields to save, and what they hold. */
  changes: Values;
  /** Something else is going on, so wait. */
  held: boolean;
  /** The record's `_version` as the form has it. */
  version: () => unknown;
  onSaved: (sent: Values, row: Row) => void;
  /** Show what's wrong under the fields, without moving the user. */
  onRefused: (error: ApiError) => void;
  onConflict: () => void;
  /** The session is over: offer to sign in. */
  onExpired: (error: unknown) => void;
};

/** Save `changes` once they stop changing, one request at a time. */
export function useAutosave(props: Props) {
  const latest = useRef(props);
  latest.current = props;
  const [session] = useState(newSession);
  const [status, setStatus] = useState<Status>({ state: 'idle' });
  // Why no more will be sent: a conflict to settle, or not signed in or allowed.
  const [stopped, setStopped] = useState(false);
  // Counts the requests that ended, to look again for what changed meanwhile.
  const [round, setRound] = useState(0);
  const running = useRef<Promise<void>>(undefined);
  // What the server said no to: not sent again until it differs.
  const refused = useRef<string>(undefined);
  // Times in a row the server couldn't be reached, or couldn't answer.
  const tries = useRef(0);
  const expired = useRef(false);
  const key = JSON.stringify(props.changes);

  const failed = (error: unknown, sent: string) => {
    const code = error instanceof ApiError ? error.status : 0;
    const passing = !(error instanceof ApiError) || code === 429 || code >= 500;
    if ([401, 403, 404, 409].includes(code)) setStopped(true);
    else if (passing) tries.current += 1;
    else refused.current = sent;
    if (code === 401) {
      expired.current = true;
      latest.current.onExpired(error);
    }
    if (code === 409) {
      setStatus({ state: 'paused' });
      return latest.current.onConflict();
    }
    if (!(error instanceof ApiError)) return setStatus({ state: 'failed', reason: t('autosave.offline') });
    if (code === 422) latest.current.onRefused(error);
    const reason = code === 401 ? t('autosave.signed_out') : Object.values(error.fields).join(', ') || error.message;
    setStatus({ state: 'failed', reason });
  };

  const send = () => {
    const { url, changes, version, onSaved } = latest.current;
    const sent = JSON.stringify(changes);
    setStatus({ state: 'saving' });
    running.current = request<Row>(url, 'PATCH', { ...changes, _version: version(), _autosave: session })
      .then(
        (row) => {
          refused.current = undefined;
          tries.current = 0;
          onSaved(changes, row);
          setStatus({ state: 'saved', at: new Date() });
        },
        (error: unknown) => failed(error, sent),
      )
      .finally(() => {
        running.current = undefined;
        setRound((n) => n + 1);
      });
  };

  useEffect(() => {
    if (!props.after || props.held || stopped || running.current || key === '{}' || key === refused.current) return;
    const timer = setTimeout(send, retryAfter(props.after, tries.current));
    return () => clearTimeout(timer);
  }, [key, props.after, props.held, stopped, round]);

  const resume = () => {
    refused.current = undefined;
    tries.current = 0;
    expired.current = false;
    setStopped(false);
    setStatus({ state: 'idle' });
  };

  // What was typed is saved once the user is back.
  useEffect(() => {
    const back = () => { if (expired.current) resume(); };
    window.addEventListener(SIGNED_IN_AGAIN, back);
    return () => window.removeEventListener(SIGNED_IN_AGAIN, back);
  }, []);

  return {
    /** Done once no request is under way. */
    settle: () => running.current ?? Promise.resolve(),
    /** Start again, on a record loaded afresh. */
    resume,
    // Undoing what was refused leaves nothing to report.
    failed: status.state === 'failed' && key !== '{}',
    message:
      status.state === 'saving' ? t('autosave.saving')
      : status.state === 'saved' ? t('autosave.saved_at', { time: timeText(status.at, locale()) })
      : status.state === 'failed' ? (key === '{}' ? '' : t('autosave.failed', { reason: status.reason }))
      : status.state === 'paused' ? t('autosave.paused')
      : '',
  };
}
