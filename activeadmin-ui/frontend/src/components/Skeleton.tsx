import { t } from '../lib/i18n';

const widths = ['w-2/3', 'w-full', 'w-5/6', 'w-1/2'];

/** Grey lines where content will be. Screen readers are told that it's loading. */
export default function Skeleton({ lines = 3, className = '' }: { lines?: number; className?: string }) {
  return (
    <div role="status" className={`animate-pulse space-y-3 motion-reduce:animate-none ${className}`}>
      <span className="sr-only">{t('app.loading')}</span>
      {Array.from({ length: lines }, (_, i) => (
        <div key={i} aria-hidden="true" className={`h-3 rounded bg-slate-200 ${widths[i % widths.length]}`} />
      ))}
    </div>
  );
}
