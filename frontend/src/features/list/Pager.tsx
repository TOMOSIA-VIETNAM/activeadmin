import { type List as Page, type Resource } from '../../api/api';
import { t } from '../../lib/i18n';

type Props = {
  resource: Resource;
  data: Page;
  perPage: string;
  onPerPage: (size: string) => void;
  onPage: (page: number) => void;
};

/** The count of rows under the table, the page size and the way to the next page. */
export default function Pager({ resource, data, perPage, onPerPage, onPage }: Props) {
  return (
  <div className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-200 px-3 py-2 text-sm text-slate-500">
    <div className="flex flex-wrap items-center gap-3">
      {data.total !== null && <span>{t('list.count', { count: data.total })}</span>}
      {(data.total !== null ? data.total > resource.page_sizes[0] : data.page > 1 || data.more || data.rows.length > resource.page_sizes[0]) && (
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
      <button type="button" className="btn" disabled={data.page <= 1} onClick={() => onPage(data.page - 1)}>{t('actions.previous')}</button>
      {data.total_pages === null
        ? t('list.page_only', { page: data.page })
        : t('list.page', { page: data.page, total: data.total_pages })}
      <button type="button" className="btn" disabled={!data.more} onClick={() => onPage(data.page + 1)}>{t('actions.next')}</button>
    </div>
  </div>
  );
}
