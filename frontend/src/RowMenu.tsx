import { type ReactNode, type ToggleEvent, useId, useRef } from 'react';
import Icon from './components/Icon';
import { t } from './i18n';

/**
 * A `⋯` button and what drops from it. A popover, so the table's scrolling
 * box can't cut it off, and Esc or a click elsewhere closes it.
 */
export default function RowMenu({ label, children }: { label: string; children: ReactNode }) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);

  // Under the button, or above it near the foot of the window.
  const place = (event: ToggleEvent) => {
    const at = button.current?.getBoundingClientRect();
    const box = menu.current;
    if (event.newState !== 'open' || !at || !box) return;
    const below = at.bottom + 4;
    box.style.top = `${below + box.offsetHeight > window.innerHeight ? at.top - box.offsetHeight - 4 : below}px`;
    box.style.left = `${Math.max(8, at.right - box.offsetWidth)}px`;
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        popoverTarget={id}
        aria-label={`${t('list.more')} ${label}`}
        className="grid size-7 pointer-coarse:size-10 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100 hover:text-slate-900"
      >
        <Icon name="more" />
      </button>
      <div
        ref={menu}
        id={id}
        popover="auto"
        onToggle={place}
        onClick={() => menu.current?.hidePopover()}
        className="popup fixed inset-auto m-0 min-w-44 rounded-lg p-1"
      >
        {children}
      </div>
    </>
  );
}
