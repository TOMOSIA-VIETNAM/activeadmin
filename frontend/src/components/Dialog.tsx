import { type FormEvent, type ReactNode, useEffect, useRef } from 'react';
import { t } from '../i18n';

type Props = {
  title: string;
  /** What the button that goes ahead is called. */
  submit: string;
  submitDisabled: boolean;
  /** The button that goes ahead is red. */
  danger?: boolean;
  onSubmit: () => void;
  onCancel: () => void;
  children: ReactNode;
};

/** A modal form, open for as long as it's shown. */
export default function Dialog({ title, submit, submitDisabled, danger, onSubmit, onCancel, children }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);

  // `showModal` rather than the `open` attribute, to trap focus and close on Esc.
  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);

  const send = (event: FormEvent) => {
    event.preventDefault();
    onSubmit();
  };

  return (
    <dialog
      ref={dialog}
      aria-label={title}
      onClose={onCancel}
      className="card m-auto w-[calc(100%-2rem)] max-w-md text-left text-sm text-slate-900 backdrop:bg-slate-900/40"
    >
      <form onSubmit={send} noValidate className="space-y-4 p-5">
        <h2 className="text-lg font-semibold">{title}</h2>
        {children}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn" onClick={onCancel}>{t('actions.cancel')}</button>
          <button type="submit" className={danger ? 'btn-danger' : 'btn-primary'} disabled={submitDisabled}>{submit}</button>
        </div>
      </form>
    </dialog>
  );
}
