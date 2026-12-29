import { useEffect, useRef } from 'react';
import { type List as Page, type Resource } from '../../api/api';
import { t } from '../../lib/i18n';

type Props = {
  resource: Resource;
  infinite?: boolean;
  data: Page;
  /** A page asked for is still on its way. */
  loadingMore?: boolean;
  /** The last load failed: only the button asks again. */
  stalled?: boolean;
  perPage: string;
  onPerPage: (size: string) => void;
  onPage: (page: number) => void;
  /** Go to another page of a list paged by cursor. */
  onCursor?: (cursor: string) => void;
};

/** The count of rows under the table, the page size and the way to the next page. */
export default function Pager({ resource, data, infinite = !!resource.infinite_scroll, loadingMore, stalled, perPage, onPerPage, onPage, onCursor }: Props) {
  const { cursors } = data;
  const end = useRef<HTMLDivElement>(null);
  const wanted = infinite && data.more && !loadingMore && !stalled;
  // Reaching the end of the table asks for the next page; the button is for when it can't.
  useEffect(() => {
    const node = end.current;
    if (!wanted || !node || typeof IntersectionObserver === 'undefined') return;
    const watcher = new IntersectionObserver((seen) => {
      if (seen.some((one) => one.isIntersecting)) onPage(data.page + 1);
    }, { rootMargin: '200px' });
    watcher.observe(node);
    return () => watcher.disconnect();
  }, [wanted, data.page, onPage]);

  if (infinite) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-200 px-3 py-2 text-sm text-slate-500">
        <span>
          {data.total !== null
            ? t('list.loaded_of', { shown: data.rows.length, count: data.total })
            : t('list.loaded', { count: data.rows.length })}
        </span>
        <div ref={end} className="flex items-center gap-2">
          {data.more && (
            <button type="button" className="btn" disabled={loadingMore} onClick={() => onPage(data.page + 1)}>
              {loadingMore ? t('app.loading') : t('list.load_more')}
            </button>
          )}
        </div>
      </div>
    );
  }
  return (
  <div className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-200 px-3 py-2 text-sm text-slate-500">
    <div className="flex flex-wrap items-center gap-3">
      {data.total !== null && <span>{t('list.count', { count: data.total })}</span>}
      {(data.total !== null ? data.total > resource.page_sizes[0] : data.page > 1 || data.more || !!cursors?.previous || data.rows.length > resource.page_sizes[0]) && (
        <select
          className="input w-auto"
          aria-label={t('list.page_size')}
          value={perPage}
          onChange={(e) => onPerPage(e.target.value)}
        >
          {resource.page_sizes.map((size) => (
            <option key={size} value={size}>{t('list.per_page', { count: size })}</option>
          ))}
        </select>
      )}
    </div>
    <div className="flex flex-wrap items-center gap-2">
      <button type="button" className="btn" disabled={cursors ? !cursors.previous || loadingMore : data.page <= 1}
        onClick={() => (cursors ? onCursor?.(cursors.previous!) : onPage(data.page - 1))}>{t('actions.previous')}</button>
      {!cursors && (data.total_pages === null
        ? t('list.page_only', { page: data.page })
        : t('list.page', { page: data.page, total: data.total_pages }))}
      <button type="button" className="btn" disabled={cursors ? !cursors.next || loadingMore : !data.more}
        onClick={() => (cursors ? onCursor?.(cursors.next!) : onPage(data.page + 1))}>{t('actions.next')}</button>
    </div>
  </div>
  );
}
