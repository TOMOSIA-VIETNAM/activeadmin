import { useEffect, useState } from 'react';
import { type Field, request } from '../../api/api';
import Dialog from '../../components/Dialog';
import Icon from '../../components/Icon';
import { t } from '../../lib/i18n';

export type Counts = {
  values: { value: string | null; count: number }[];
  more: boolean;
};

export function DistributionButton({ field, onOpen, labeled }: {
  field: Field;
  onOpen: (key: string) => void;
  labeled?: boolean;
}) {
  const label = t('list.distribution.title', { field: field.label });
  return (
    <button
      type="button"
      aria-label={label}
      aria-haspopup="dialog"
      title={label}
      className={labeled ? 'btn' : 'ms-1 inline-flex cursor-pointer rounded p-1 align-middle hover:text-brand-700 focus-visible:outline-brand-600'}
      onClick={() => onOpen(field.key)}
    >
      <Icon name="chart" />
      {labeled && field.label}
    </button>
  );
}

export default function Distribution({ field, url, onClose }: {
  field: Field;
  url: string;
  onClose: () => void;
}) {
  const [data, setData] = useState<Counts>();
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let stale = false;
    request<Counts>(url)
      .then((result) => { if (!stale) setData(result); })
      .catch(() => { if (!stale) setFailed(true); });
    return () => { stale = true; };
  }, [url]);

  const highest = data?.values[0]?.count ?? 1;
  const label = (value: string | null) => value === null || value === ''
    ? t('list.distribution.blank')
    : field.options.find((option) => option.value === value)?.label ?? value;

  return (
    <Dialog title={t('list.distribution.title', { field: field.label })} onCancel={onClose} closesOnBackdrop>
      {failed && <p role="alert" className="text-red-700">{t('list.distribution.failed')}</p>}
      {!data && !failed && <p role="status">{t('app.loading')}</p>}
      {data?.values.length === 0 && <p role="status">{t('list.distribution.empty')}</p>}
      {!!data?.values.length && (
        <ul className="max-h-[50vh] space-y-3 overflow-auto">
          {data.values.map(({ value, count }) => (
            <li key={JSON.stringify(value)} className="space-y-1">
              <div className="flex justify-between gap-3">
                <span className="wrap-anywhere">{label(value)}</span>
                <span className="tabular-nums">{count.toLocaleString(document.documentElement.lang)}</span>
              </div>
              <div aria-hidden="true" className="h-2 overflow-hidden rounded-full bg-slate-100">
                <div className="h-full rounded-full bg-brand-600" style={{ width: `${100 * count / highest}%` }} />
              </div>
            </li>
          ))}
        </ul>
      )}
      {data?.more && <p className="text-xs text-slate-600">{t('list.distribution.more')}</p>}
    </Dialog>
  );
}
