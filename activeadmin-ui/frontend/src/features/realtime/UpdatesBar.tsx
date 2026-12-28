import { t } from '../../lib/i18n';

/**
 * Says quietly that what's on screen has changed, and offers to load it. It
 * lies over the page, so that nothing moves under the pointer, and stays in
 * sight as the page scrolls. `nested` keeps a related list's below the page's.
 */
export default function UpdatesBar({ shown, nested, onRefresh }: { shown: boolean; nested?: boolean; onRefresh: () => void }) {
  return (
    // Always there, so that screen readers hear the text arrive.
    <div role="status" className={`pointer-events-none sticky z-20 h-0 ${nested ? 'top-[calc(var(--header-height,0px)+4rem)]' : 'top-[calc(var(--header-height,0px)+0.5rem)]'}`}>
      {shown && (
        <div className="absolute inset-x-0 top-0 flex justify-center px-2">
          <div className="pointer-events-auto flex flex-wrap items-center justify-center gap-x-3 gap-y-1 rounded-md border border-sky-200 bg-sky-50 px-4 py-2 text-sm text-sky-800 shadow-md">
            <span>{t('realtime.updates')}</span>
            <button type="button" className="btn" onClick={onRefresh}>{t('realtime.refresh')}</button>
          </div>
        </div>
      )}
    </div>
  );
}
