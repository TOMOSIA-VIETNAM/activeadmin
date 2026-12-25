import { Fragment, type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from 'react';
import Icon from '../../components/Icon';
import { t } from '../../lib/i18n';

export type Option = { value: string; label: string; group?: string; depth?: number };

type Props = {
  id: string;
  /** What's chosen, by name; empty when nothing is. */
  shown: string;
  value: string;
  onChange: (value: string) => void;
  /** What choosing nothing is called. */
  none: string;
  /** What has been typed, and the options that match it (`undefined` while loading). */
  text: string;
  onText: (text: string) => void;
  matches: Option[] | undefined;
  className: string;
  label?: string;
  allowBlank?: boolean;
};

/** A box to type in, with what matches listed under it. */
export default function Combobox(props: Props) {
  const { id, shown, value, onChange, none, text, onText, matches, className, label, allowBlank = true } = props;
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const list = `${id}-choices`;

  const options = allowBlank ? [{ value: '', label: none }, ...(matches ?? [])] : matches ?? [];
  // With something typed, Enter takes the first match rather than "nothing".
  const found = matches?.map((m) => m.value).join();
  useEffect(() => setAt(allowBlank && text && found ? 1 : 0), [found]);
  useEffect(() => {
    document.getElementById(`${list}-${at}`)?.scrollIntoView({ block: 'nearest' });
  }, [at]);

  const input = useRef<HTMLInputElement>(null);
  const popup = useRef<HTMLUListElement>(null);
  // The list goes in the top layer, so no card, table or dialog cuts it off.
  // That means placing it by hand: under the box, or over it where there's
  // more room.
  useLayoutEffect(() => {
    const ul = popup.current;
    const box = input.current;
    if (!open || !ul || !box) return;
    ul.showPopover();
    const place = (event?: Event) => {
      // Scrolling the list itself moves nothing, and resizing it would lose the place.
      if (event?.target === ul) return;
      const at = box.getBoundingClientRect();
      const below = window.innerHeight - at.bottom - 8;
      const above = at.top - 8;
      ul.style.maxHeight = '';
      const up = ul.offsetHeight > below && above > below;
      ul.style.maxHeight = `${Math.min(ul.offsetHeight, up ? above : below)}px`;
      ul.style.width = `${Math.max(at.width, 224)}px`;
      ul.style.left = `${Math.max(8, Math.min(at.left, window.innerWidth - ul.offsetWidth - 8))}px`;
      ul.style.top = `${up ? at.top - ul.offsetHeight - 4 : at.bottom + 4}px`;
    };
    place();
    window.addEventListener('scroll', place, true);
    window.addEventListener('resize', place);
    return () => {
      window.removeEventListener('scroll', place, true);
      window.removeEventListener('resize', place);
    };
  }, [open, found]);

  const close = () => {
    setOpen(false);
    onText('');
  };
  const choose = (chosen: string) => {
    onChange(chosen);
    close();
  };

  const key = (event: KeyboardEvent) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!open) return setOpen(true);
      const step = event.key === 'ArrowDown' ? 1 : -1;
      if (options.length) setAt((now) => Math.min(Math.max(now + step, 0), options.length - 1));
    } else if (event.key === 'Enter' && open) {
      // Choose, without sending the form.
      event.preventDefault();
      if (options[at]) choose(options[at].value);
    } else if (event.key === 'Escape' && open) {
      event.preventDefault();
      close();
    }
  };

  return (
    <div className="relative">
      <input
        ref={input}
        id={id}
        role="combobox"
        aria-label={label}
        aria-expanded={open}
        aria-controls={list}
        aria-activedescendant={open && options[at] ? `${list}-${at}` : undefined}
        aria-autocomplete="list"
        autoComplete="off"
        className={`${className} pe-8`}
        // Closed, it shows what's chosen; open, what's being typed.
        value={open ? text : shown}
        placeholder={open ? t('form.type_to_search') : none}
        onFocus={() => setOpen(true)}
        onClick={() => setOpen(true)}
        onBlur={close}
        onChange={(e) => {
          onText(e.target.value);
          setOpen(true);
        }}
        onKeyDown={key}
      />
      {/* What sets it apart from a plain text box. */}
      <span className="pointer-events-none absolute inset-y-0 end-2 flex items-center text-slate-500">
        <Icon name="chevrons" />
      </span>
      {/* Always there, so a screen reader hears it change. */}
      <p role="status" className="sr-only">
        {open && matches ? (matches.length ? t('form.match_count', { count: matches.length }) : t('form.no_matches')) : ''}
      </p>
      {open && (
        <ul
          ref={popup}
          id={list}
          role="listbox"
          popover="manual"
          className="popup inset-auto m-0 max-h-64 overflow-y-auto rounded-md py-1 text-sm text-slate-700"
          // Dragging its scrollbar mustn't take focus from the box.
          onMouseDown={(e) => e.preventDefault()}
        >
          {options.map((o, i) => (
            <Fragment key={o.value}>
              {/* Not an option: the arrow keys and numbering skip it. */}
              {o.group !== undefined && o.group !== options[i - 1]?.group && (
                <li role="presentation" className="px-3 pb-0.5 pt-2 text-xs font-medium uppercase tracking-wide text-slate-400">
                  {o.group}
                </li>
              )}
              <li
                id={`${list}-${i}`}
                role="option"
                aria-selected={o.value === value}
                className={`cursor-pointer px-3 py-1.5 ${i === at ? 'bg-brand-50 text-brand-700' : ''}`}
                // Before the input loses focus and closes the list.
                onMouseDown={(e) => {
                  e.preventDefault();
                  choose(o.value);
                }}
                onMouseEnter={() => setAt(i)}
                style={o.depth ? { paddingInlineStart: `${o.depth + 0.75}rem` } : undefined}
              >
                {o.label}
              </li>
            </Fragment>
          ))}
          {matches?.length === 0 && <li className="px-3 py-1.5 text-slate-400">{t('form.no_matches')}</li>}
        </ul>
      )}
    </div>
  );
}
