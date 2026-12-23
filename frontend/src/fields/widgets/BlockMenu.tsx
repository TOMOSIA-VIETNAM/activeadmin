import { useId, useRef } from 'react';
import type { Field } from '../../api/api';
import { MenuIcon } from '../../components/Icon';

/** A button that drops the types of block there are, to add one of. */
export default function BlockMenu({ blocks, label, compact, onPick }: { blocks: Field[]; label: string; compact?: boolean; onPick: (block: Field) => void }) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  // Below the button, or above it where there is no room.
  const place = () => {
    const box = menu.current;
    if (!box?.matches(':popover-open')) return;
    const at = button.current!.getBoundingClientRect();
    const below = at.bottom + 4;
    const top = below + box.offsetHeight > innerHeight - 8 ? at.top - box.offsetHeight - 4 : below;
    const edge = document.documentElement.dir === 'rtl' ? at.right - box.offsetWidth : at.left;
    box.style.top = `${Math.max(8, top)}px`;
    box.style.left = `${Math.max(8, Math.min(edge, innerWidth - box.offsetWidth - 8))}px`;
    box.querySelector('button')?.focus();
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        popoverTarget={id}
        className={compact ? 'mx-auto flex min-h-6 pointer-coarse:min-h-10 w-full cursor-pointer items-center justify-center rounded-md text-slate-400 hover:bg-slate-100 hover:text-slate-700' : 'btn'}
        aria-label={compact ? label : undefined}
        title={compact ? label : undefined}
      >
        {compact ? '+' : label}
      </button>
      <div ref={menu} id={id} popover="auto" onToggle={place} className="popup fixed inset-auto m-0 max-h-[calc(100dvh-1rem)] w-56 overflow-y-auto rounded-lg p-1">
        {blocks.map((block) => (
          <button
            key={block.key}
            type="button"
            className="menu-item flex items-center gap-2"
            onClick={() => {
              menu.current?.hidePopover();
              onPick(block);
            }}
          >
            {block.icon && <MenuIcon icon={block.icon} />}
            <span className="min-w-0 break-words">{block.label}</span>
          </button>
        ))}
      </div>
    </>
  );
}
