import { type ReactNode, type ToggleEvent, useEffect, useId, useRef, useState, useSyncExternalStore } from 'react';
import { shortId, type Id } from '../../api/api';
import { t } from '../../lib/i18n';

const mouse = () => window.matchMedia('(hover: hover) and (pointer: fine)');

/** Whether the main pointer can hover. Touch screens keep row controls in sight instead. */
export function useMouse() {
  return useSyncExternalStore(
    (changed) => {
      const query = mouse();
      query.addEventListener('change', changed);
      return () => query.removeEventListener('change', changed);
    },
    () => mouse().matches,
  );
}

/**
 * A row's controls behind a button. They open on a click, never on hover, and
 * under the button rather than over the row, so a click meant for the checkbox
 * or a second click on the button can't land on one of them.
 */
export default function RowMenu({ id, right, shown, tab, children }: {
  id: Id;
  right: boolean;
  /** In sight without hovering over the row. */
  shown?: boolean;
  tab?: number;
  children: ReactNode;
}) {
  const menuId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const panel = useRef<HTMLDivElement>(null);

  // It's placed against the window, so it would stay behind when anything scrolls.
  useEffect(() => {
    if (!open) return;
    const close = (event: Event) => {
      const menu = panel.current;
      if (menu && !menu.contains(event.target as Node) && !menu.querySelector('dialog[open]')) menu.hidePopover();
    };
    document.addEventListener('scroll', close, true);
    return () => document.removeEventListener('scroll', close, true);
  }, [open]);

  const toggled = (event: ToggleEvent<HTMLDivElement>) => {
    // Menus and dialogs of the controls inside report their own toggles here too.
    if (event.target !== event.currentTarget) return;
    const opening = event.newState === 'open';
    setOpen(opening);
    const at = trigger.current?.getBoundingClientRect();
    const menu = event.currentTarget;
    if (!opening || !at) return;
    const gap = 4;
    const below = at.bottom + gap;
    const top = below + menu.offsetHeight > window.innerHeight ? at.top - menu.offsetHeight - gap : below;
    const left = right ? at.right - menu.offsetWidth : at.left;
    menu.style.top = `${top}px`;
    menu.style.left = `${Math.max(gap, Math.min(left, window.innerWidth - menu.offsetWidth - gap))}px`;
  };

  const label = t('list.row_controls_for', { id: shortId(id) });
  return (
    <>
      <button
        ref={trigger}
        type="button"
        tabIndex={tab}
        popoverTarget={menuId}
        aria-label={label}
        aria-expanded={open}
        className={`btn-icon mx-auto ${open ? 'bg-slate-100' : shown ? '' : 'opacity-0 group-hover/row:opacity-100 focus-visible:opacity-100'}`}
      >
        <span aria-hidden="true">⋯</span>
      </button>
      <div
        ref={panel}
        id={menuId}
        popover="auto"
        onToggle={toggled}
        onKeyDown={(event) => {
          // A dialog or menu opened from in here closes itself first.
          const inner = event.currentTarget.querySelector('dialog[open], :popover-open');
          if (event.key !== 'Escape' || event.defaultPrevented || inner) return;
          event.preventDefault();
          event.currentTarget.hidePopover();
          trigger.current?.focus();
        }}
        data-row-control
        className="popup fixed inset-auto m-0 rounded-md p-1"
      >
        {children}
      </div>
    </>
  );
}
