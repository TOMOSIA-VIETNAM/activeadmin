import { useState } from 'react';
import ActionForm from './ActionForm';
import { type ActionDone, type CustomAction, endpoint, request, type Resource, type Id, type Row, saveSent } from '../../api/api';
import { follow as open } from '../../app/route';
import { follow } from '../../lib/jobs';

type Props = {
  resource: Resource;
  /** The records to run on. */
  ids?: Id[];
  /** Offer the actions that run on no record, rather than those that do. */
  standalone?: boolean;
  /** Ask before running, whether or not the action does. */
  confirm?: boolean;
  /** The page the buttons are on. */
  view: 'index' | 'show';
  /** The keys of the actions to offer; all of them if not given. */
  only?: string[];
  /** The chosen rows, where each says which actions run on it. */
  rows?: Row[];
  /** Called after a successful run, with the message to show. */
  onDone: (message: string) => void;
  onError: (e: unknown) => void;
};

export const actionsOn = (resource: Resource, view: Props['view']) =>
  resource.actions.filter((a) => !a.standalone && (!a.view || a.view === view));

/** One button per custom action. Those that ask for input open a form. */
export default function Actions({ resource, ids = [], standalone, confirm, view, only, rows, onDone, onError }: Props) {
  const [running, setRunning] = useState(false);
  const [asking, setAsking] = useState<CustomAction>();

  /** Rejects if the run fails, so a form can show what was wrong. */
  const run = (action: CustomAction, input: Record<string, unknown>, confirmation = '') => {
    setRunning(true);
    const body = { ids, input, confirmation };
    return request<ActionDone>(`${endpoint(resource)}/actions/${action.key}`, 'POST', body)
      .then(({ message, redirect, download, job }) => {
        setAsking(undefined);
        if (job) follow(job);
        if (download) saveSent(download);
        onDone(message);
        if (redirect) open(redirect, message);
      })
      .finally(() => setRunning(false));
  };

  // The chosen records, less those it would skip.
  const count = (key: string) =>
    ids.length - (rows?.filter((r) => r._can && !r._can.actions.includes(key)).length ?? 0);

  const offered = standalone
    ? resource.actions.filter((a) => a.standalone)
    : actionsOn(resource, view).filter((a) => !only || only.includes(a.key));
  const nothing = !standalone && ids.length === 0;

  return (
    <>
      {offered.map((a) => (
        <button
          key={a.key}
          type="button"
          className={a.destructive ? 'btn-danger' : 'btn'}
          disabled={running || nothing}
          onClick={() => (confirm || a.confirm || a.fields.length > 0 ? setAsking(a) : run(a, {}).catch(onError))}
        >
          {a.label}
        </button>
      ))}
      {asking && !nothing && (
        <ActionForm
          key={asking.key}
          action={asking}
          confirm={confirm}
          count={count(asking.key)}
          running={running}
          onRun={(input, confirmation) => run(asking, input, confirmation)}
          onCancel={() => setAsking(undefined)}
          onError={onError}
        />
      )}
    </>
  );
}
