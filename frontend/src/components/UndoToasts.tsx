import { undo, useHeld } from '../lib/undo';
import { t } from '../lib/i18n';

/** A message for each delete that can still be taken back, with the button to do it. */
export default function UndoToasts() {
  const toasts = useHeld().filter((h) => !h.sending);
  if (!toasts.length) return null;
  return (
    <div className="fixed bottom-4 left-1/2 z-50 flex w-[calc(100%-2rem)] max-w-md -translate-x-1/2 flex-col gap-2">
      {toasts.map((toast) => (
        <p key={toast.key} role="status" className="flex items-center justify-between gap-4 rounded-md bg-slate-900 px-4 py-3 text-sm text-white shadow-lg">
          <span>{toast.message}</span>
          <button type="button" className="cursor-pointer font-semibold text-brand-200 hover:underline" onClick={() => undo(toast.key)}>
            {t('actions.undo')}
          </button>
        </p>
      ))}
    </div>
  );
}
