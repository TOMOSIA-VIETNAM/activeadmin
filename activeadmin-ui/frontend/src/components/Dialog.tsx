import { type FormEvent, type MouseEvent, type ReactNode, useEffect, useRef } from 'react';
import { t } from '../lib/i18n';
import KeyHint from './KeyHint';

type Props = {
  title: string;
  /** What the button that goes ahead is called. */
  submit?: string;
  submitDisabled?: boolean;
  /** The button that goes ahead is red. */
  danger?: boolean;
  wide?: boolean;
  /** A click outside closes it. */
  closesOnBackdrop?: boolean;
  onSubmit?: () => void;
  onOpen?: (dialog: HTMLDialogElement) => void;
  onCancel: () => void;
  children: ReactNode;
  /** The caller renders its own form and buttons. */
  formless?: boolean;
  preventCancel?: boolean;
  /** Asked when Esc is pressed. */
  mayCancel?: () => boolean;
};

/** The open dialogs, the one on top last. */
const shown: HTMLDialogElement[] = [];

/** A modal form, open for as long as it's shown. */
export default function Dialog({ title, submit, submitDisabled, danger, wide, closesOnBackdrop, onSubmit, onOpen, onCancel, children, formless, preventCancel, mayCancel }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);

  // `showModal` rather than the `open` attribute, to trap focus and close on Esc.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    if (dialog.current && !dialog.current.open) {
      dialog.current.showModal();
      onOpen?.(dialog.current);
    }
    // Once it's gone, the keyboard is back on the button that opened it.
    // Also when the button is in a dialog that stays open under this one.
    return () => void setTimeout(() => (!document.querySelector('dialog[open]') || opener?.closest('dialog[open]')) && opener?.focus());
  }, []);

  const guard = useRef({ preventCancel, mayCancel });
  guard.current = { preventCancel, mayCancel };
  // A browser lets `onCancel` below stop Esc once, and closes the dialog the
  // second time: the key itself is what has to be stopped.
  useEffect(() => {
    const element = dialog.current!;
    shown.push(element);
    const onKey = (event: KeyboardEvent) => {
      const { preventCancel, mayCancel } = guard.current;
      if (event.key !== 'Escape' || event.defaultPrevented || shown.at(-1) !== element) return;
      if (!preventCancel && !mayCancel) return;
      event.preventDefault();
      if (!preventCancel && mayCancel?.()) element.close();
    };
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('keydown', onKey);
      shown.splice(shown.indexOf(element), 1);
    };
  }, []);

  // A drag that ends outside, such as one selecting text, isn't a click there.
  const pressedOutside = useRef(false);
  const outside = ({ clientX: x, clientY: y }: MouseEvent) => {
    const box = dialog.current!.getBoundingClientRect();
    return x < box.left || x > box.right || y < box.top || y > box.bottom;
  };

  const send = (event: FormEvent) => {
    event.preventDefault();
    onSubmit?.();
  };

  return (
    <dialog
      ref={dialog}
      aria-label={title}
      // Stopped here: a dialog opened from inside another closes by itself.
      onClose={(event) => { event.stopPropagation(); onCancel(); }}
      onCancel={(event) => { event.stopPropagation(); if (preventCancel || mayCancel?.() === false) event.preventDefault(); }}
      onMouseDown={(e) => (pressedOutside.current = e.target === dialog.current && outside(e))}
      onClick={(e) => {
        if (closesOnBackdrop && pressedOutside.current && e.target === dialog.current && outside(e)) {
          dialog.current?.close();
        }
      }}
      className={`card m-auto w-[calc(100%-2rem)] ${wide ? 'max-w-2xl' : 'max-w-md'} text-start text-sm font-normal whitespace-normal text-slate-900 backdrop:bg-ink/40`}
    >
      {formless ? (
        <div className="space-y-4 p-5">
          <h2 className="text-lg font-semibold">{title}</h2>
          {children}
        </div>
      ) : <form onSubmit={send} noValidate className="space-y-4 p-5">
        <h2 className="text-lg font-semibold">{title}</h2>
        {children}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn" onClick={onCancel}>{t(submit ? 'actions.cancel' : 'actions.close')}</button>
          {submit && <button type="submit" data-hotkey="save" className={danger ? 'btn-danger' : 'btn-primary'} disabled={submitDisabled}>{submit} <KeyHint action="save" /></button>}
        </div>
      </form>}
    </dialog>
  );
}
