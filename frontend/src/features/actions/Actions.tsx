import { type ReactNode, type ToggleEvent, useId, useRef, useState } from 'react';
import ActionForm from './ActionForm';
import { type ActionDone, type CustomAction, endpoint, request, type Resource, type Id, type NoticeContent, type Row, saveSent } from '../../api/api';
import { follow as open } from '../../app/route';
import { follow } from '../../lib/jobs';
import Icon, { MenuIcon } from '../../components/Icon';
import { t } from '../../lib/i18n';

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
  onDone: (message: NoticeContent) => void;
  onError: (e: unknown) => void;
  /** A last line of the menu, under a rule. Only drawn when the actions share a popup. */
  last?: ReactNode;
};

export const actionsOn = (resource: Resource, view: Props['view']) =>
  resource.actions.filter((a) => !a.standalone && (!a.view || a.view === view));

function ActionLabel({ action }: { action: CustomAction }) {
  return (
    <>
      {action.icon && <span aria-hidden="true" className="shrink-0"><MenuIcon icon={action.icon} /></span>}
      {action.label}
    </>
  );
}

/** A single action is a button. Multiple actions share a popup. */
export default function Actions({ resource, ids = [], standalone, confirm, view, only, rows, onDone, onError, last }: Props) {
  const [running, setRunning] = useState(false);
  const [asking, setAsking] = useState<CustomAction>();
  const menuId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);

  /** Rejects if the run fails, so a form can show what was wrong. */
  const run = (action: CustomAction, input: Record<string, unknown>, confirmation = '') => {
    setRunning(true);
    const body = { ids, input, confirmation };
    return request<ActionDone>(`${endpoint(resource)}/actions/${action.key}`, 'POST', body)
      .then(({ message, feedback, redirect, download, job }) => {
        setAsking(undefined);
        if (job) follow(job);
        if (download) saveSent(download);
        const notice = feedback?.length ? feedback : message;
        onDone(notice);
        if (redirect) open(redirect, notice);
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
  const disabled = running || nothing;
  const first = offered[0];

  const choose = (action: CustomAction) => {
    if (confirm || action.confirm || action.fields.length > 0) setAsking(action);
    else run(action, {}).catch(onError);
  };

  const place = (event: ToggleEvent<HTMLDivElement>) => {
    const at = trigger.current?.getBoundingClientRect();
    if (!at || event.newState !== 'open') return;
    const panel = event.currentTarget;
    const gap = 6;
    panel.style.maxHeight = '';
    const below = window.innerHeight - at.bottom;
    const above = below < panel.offsetHeight + gap && at.top > below;
    panel.style.maxHeight = `${Math.max(0, (above ? at.top : below) - gap * 2)}px`;
    panel.style.top = `${above ? at.top - panel.offsetHeight - gap : at.bottom + gap}px`;
    panel.style.left = `${Math.max(gap, Math.min(at.left, window.innerWidth - panel.offsetWidth - gap))}px`;
    panel.querySelector('button')?.focus();
  };

  return (
    <>
      {offered.length === 1 && (
        <button
          type="button"
          className={first.destructive ? 'btn-danger' : 'btn'}
          disabled={disabled}
          onClick={() => choose(first)}
        >
          <ActionLabel action={first} />
        </button>
      )}
      {offered.length > 1 && (
        <>
          <button ref={trigger} type="button" popoverTarget={menuId} className="btn" disabled={disabled}>
            {t('actions.menu')}
            <Icon name="chevrons" />
          </button>
          <div
            ref={popup}
            id={menuId}
            popover="auto"
            onToggle={place}
            role="group"
            aria-label={t('actions.menu')}
            className="popup fixed inset-auto m-0 w-56 max-w-[calc(100vw-1rem)] overflow-y-auto rounded-md p-1"
          >
            {offered.map((action, at) => (
              <div key={action.key}>
                {at > 0 && (offered[at - 1].group ?? 0) !== (action.group ?? 0) && (
                  <hr className="my-1 border-slate-200" />
                )}
                <button
                  type="button"
                  disabled={disabled}
                  className={`menu-item flex items-center gap-2 ${action.destructive ? 'text-red-700' : ''}`}
                  onClick={() => {
                    popup.current?.hidePopover();
                    trigger.current?.focus();
                    choose(action);
                  }}
                >
                  <ActionLabel action={action} />
                </button>
              </div>
            ))}
            {last && (
              <>
                <hr className="my-1 border-slate-200" />
                <div onClick={() => popup.current?.hidePopover()}>{last}</div>
              </>
            )}
          </div>
        </>
      )}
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
