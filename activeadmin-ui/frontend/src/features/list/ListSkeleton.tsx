import { t } from '../../lib/i18n';

/** Placeholder for the first load. Existing results stay visible on refresh. */
export default function ListSkeleton({ cards = false, columns = 3 }: { cards?: boolean; columns?: number }) {
  return (
    <div role="status" className="p-3">
      <span className="sr-only">{t('list.loading_records')}</span>
      <div aria-hidden="true" className={cards ? 'grid gap-3 motion-safe:animate-pulse sm:grid-cols-3' : 'divide-y divide-slate-100 motion-safe:animate-pulse'}>
        {[0, 1, 2].map((row) => (
          <div key={row} className={cards ? 'space-y-3 rounded-md border border-slate-200 p-3' : 'flex items-center gap-4 py-3'}>
            {Array.from({ length: cards ? 3 : Math.max(1, Math.min(columns, 6)) }, (_, cell) => (
              <div key={cell} className={`h-3 rounded bg-slate-200 ${cards ? (cell === 0 ? 'w-2/5' : 'w-4/5') : 'min-w-0 flex-1'}`} />
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}
