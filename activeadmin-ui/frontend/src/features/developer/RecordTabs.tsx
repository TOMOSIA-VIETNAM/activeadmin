import { type KeyboardEvent, type ReactNode, Suspense, lazy, useId, useRef, useState } from 'react';
import Skeleton from '../../components/Skeleton';
import { t } from '../../lib/i18n';

const RawRecord = lazy(() => import('./RawRecord'));

/**
 * A record, and beside it for a developer every column of it. Without `url`,
 * just the record. The record stays mounted, so a form keeps what was typed.
 */
export default function RecordTabs({ url, revision, onError, children }: {
  url?: string;
  /** Changes when the record has been loaded again. */
  revision?: number;
  onError: (error: unknown) => void;
  children: ReactNode;
}) {
  const [raw, setRaw] = useState(false);
  const uid = useId();
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  if (!url) return <>{children}</>;

  const open = (next: boolean) => {
    setRaw(next);
    buttons.current[next ? 1 : 0]?.focus();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') open(!raw);
    else if (event.key === 'Home') open(false);
    else if (event.key === 'End') open(true);
    else return;
    event.preventDefault();
  };
  return (
    <>
      <div role="tablist" aria-label={t('developer.record_views')} onKeyDown={onKeyDown}
        className="mb-3 flex flex-wrap gap-1 border-b border-slate-200 print:hidden">
        {[false, true].map((tab, index) => (
          <button
            key={index}
            ref={(element) => { buttons.current[index] = element; }}
            type="button"
            role="tab"
            id={`${uid}-tab-${index}`}
            aria-controls={`${uid}-panel-${index}`}
            aria-selected={raw === tab}
            tabIndex={raw === tab ? 0 : -1}
            onClick={() => setRaw(tab)}
            className={`-mb-px cursor-pointer border-b-2 px-3 py-1.5 text-sm font-medium ${
              raw === tab ? 'border-brand-600 text-brand-700' : 'border-transparent text-slate-500 hover:text-slate-800'
            }`}
          >
            {t(tab ? 'developer.raw_tab' : 'developer.record_tab')}
          </button>
        ))}
      </div>
      <div role="tabpanel" id={`${uid}-panel-0`} aria-labelledby={`${uid}-tab-0`} hidden={raw}>{children}</div>
      <div role="tabpanel" id={`${uid}-panel-1`} aria-labelledby={`${uid}-tab-1`} hidden={!raw}>
        {raw && (
          <Suspense fallback={<div className="card p-4"><Skeleton lines={6} /></div>}>
            <RawRecord key={revision} url={`${url}/raw`} onError={onError} />
          </Suspense>
        )}
      </div>
    </>
  );
}
