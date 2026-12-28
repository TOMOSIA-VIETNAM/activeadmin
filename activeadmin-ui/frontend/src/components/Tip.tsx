import { type ReactNode, type SyntheticEvent, useState } from 'react';
import { rtl } from '../lib/i18n';

type Props = {
  /** The name of what's under it; none, no tip. */
  text?: string;
  side?: 'top' | 'right';
  className?: string;
  openOnClick?: boolean;
  children: ReactNode;
};

/**
 * Shows a name beside a button that is only a drawing, on hover and on focus.
 * Placed against the window, so a scrolling box can't cut it off. Screen
 * readers get the name from the button itself.
 */
export default function Tip({ text, side = 'top', className = 'inline-flex', openOnClick = false, children }: Props) {
  const [at, setAt] = useState<DOMRect>();
  const show = (e: SyntheticEvent) => setAt(e.currentTarget.getBoundingClientRect());
  const hide = () => setAt(undefined);
  return (
    <span
      className={className}
      onMouseEnter={show}
      onMouseLeave={hide}
      onFocus={show}
      onBlur={hide}
      onClick={openOnClick ? show : hide}
      onKeyDown={(event) => {
        if (openOnClick && at && event.key === 'Escape') {
          event.preventDefault();
          event.stopPropagation();
          hide();
        }
      }}
    >
      {children}
      {text && at && (
        <span
          aria-hidden="true"
          className={`pointer-events-none fixed z-30 rounded-md bg-ink px-2 py-1 text-xs font-medium text-on-dark ${openOnClick ? 'w-max max-w-56 whitespace-normal break-words' : 'whitespace-nowrap'}`}
          style={
            openOnClick
              ? { top: at.bottom + 6, left: Math.max(8, Math.min(at.left, window.innerWidth - 232)) }
              : side === 'right'
                ? {
                    top: at.top + at.height / 2,
                    ...(rtl() ? { right: window.innerWidth - at.left + 8 } : { left: at.right + 8 }),
                    transform: 'translateY(-50%)',
                  }
                : at.top < 40
                  ? { top: at.bottom + 6, left: at.left + at.width / 2, transform: 'translateX(-50%)' }
                  : { top: at.top - 6, left: at.left + at.width / 2, transform: 'translate(-50%, -100%)' }
          }
        >
          {text}
        </span>
      )}
    </span>
  );
}
