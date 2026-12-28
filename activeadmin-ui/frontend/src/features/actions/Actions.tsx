import { createPortal } from 'react-dom';
import { type ReactNode, type ToggleEvent, useId, useRef } from 'react';
import { type CustomAction, type ActionParent, type Resource, type Id, type NoticeContent, type Row } from '../../api/api';
import useActionFlow from './useActionFlow';
import Icon, { MenuIcon } from '../../components/Icon';
import { t } from '../../lib/i18n';

type Props = {
  resource: Resource;
  parent?: ActionParent;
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
  /** Restrict or exclude actions for a declared toolbar. */
  actionKey?: string;
  exclude?: string[];
  /** Keep an action dialog open after its toolbar popover closes. */
  portal?: boolean;
  /** Draw a single action that has an icon as just the icon, with its label as a tooltip, to save room in a table row. */
  compact?: boolean;
  /** The chosen rows, where each says which actions run on it. */
  rows?: Row[];
  /** Called after a successful run, with the message to show. */
  onDone: (message: NoticeContent) => void;
  onError: (e: unknown) => void;
  /** A last line of the menu, under a rule. Only drawn when the actions share a popup. */
  last?: ReactNode;
};

const meetsParent = (action: CustomAction, parent?: ActionParent) =>
  !action.association || (action.association.resource === parent?.resource && action.association.key === parent.key);

export const actionsOn = (resource: Resource, view: Props['view'], parent?: ActionParent) =>
  resource.actions.filter((a) => !a.standalone && (!a.view || a.view === view) && meetsParent(a, parent));

export function offeredActions(resource: Resource, view: Props['view'], parent?: ActionParent, standalone?: boolean, only?: string[]) {
  return standalone
    ? resource.actions.filter((a) => a.standalone && meetsParent(a, parent) && (!parent || a.view !== 'show'))
    : actionsOn(resource, view, parent).filter((a) => !only || only.includes(a.key));
}

export function ActionLabel({ action }: { action: CustomAction }) {
  return (
    <>
      {action.icon && <span aria-hidden="true" className="shrink-0"><MenuIcon icon={action.icon} /></span>}
      {action.label}
    </>
  );
}

/** A single action is a button. Multiple actions share a popup. */
export default function Actions({ resource, parent, ids = [], standalone, confirm, view, only, actionKey, exclude, portal, compact, rows, onDone, onError, last }: Props) {
  const { choose: openAction, running, form } = useActionFlow(onError, onDone);
  const menuId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);

  // The chosen records, less those it would skip.
  const count = (key: string) =>
    ids.length - (rows?.filter((r) => r._can && !r._can.actions.includes(key)).length ?? 0);

  const offered = offeredActions(resource, view, parent, standalone, only)
    .filter(({ key }) => (!actionKey || key === actionKey) && !exclude?.includes(key));
  const nothing = !standalone && ids.length === 0;
  const disabled = running || nothing;
  const first = offered[0];

  const choose = (action: CustomAction) =>
    openAction({ resource, parent, action, ids, count: count(action.key), confirm });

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
      {offered.length === 1 && compact && first.icon && (
        <button
          type="button"
          className={`btn-icon ${first.destructive ? 'text-red-600 hover:bg-red-50 hover:text-red-700' : ''}`}
          disabled={disabled}
          aria-label={first.label}
          title={first.label}
          onClick={() => choose(first)}
        >
          <MenuIcon icon={first.icon} />
        </button>
      )}
      {offered.length === 1 && !(compact && first.icon) && (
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
      {portal && form ? createPortal(form, document.body) : form}
    </>
  );
}
