import type { Row } from '../../api/api';
import { MenuIcon } from '../../components/Icon';
import { momentText } from '../../lib/datetime';
import { locale, t } from '../../lib/i18n';

/** Compact details for an existing record. */
export default function DiscreetInformation({ row }: { row?: Row }) {
  if (!row?._discreet?.length) return null;
  return (
    <div className="me-auto flex min-w-0 flex-wrap items-center self-end gap-x-3 gap-y-1 text-sm text-slate-600">
      {row._discreet.map((item) => {
        switch (item.kind) {
          case 'id':
            return <span key="id" className="min-w-0 wrap-anywhere">{t('discreet.id')} <span className="font-medium">{row.id}</span></span>;
          case 'timestamps':
            return (
              <details key="timestamps">
                <summary className="cursor-pointer select-none">{t('discreet.timestamps')}</summary>
                <dl className="mt-1 space-y-1 text-xs">
                  {item.values.map(({ key, value }) => (
                    <div key={key} className="flex flex-wrap gap-x-2">
                      <dt>{t(`discreet.${key}`)}</dt>
                      <dd><time dateTime={value}>{momentText(value, locale())}</time></dd>
                    </div>
                  ))}
                </dl>
              </details>
            );
          case 'link':
            return (
              <a key={`link:${item.key}`} href={item.url} className="inline-flex min-w-0 items-center gap-1 wrap-anywhere text-brand-700 underline">
                {item.icon && (
                  <span aria-hidden="true" className="inline-flex shrink-0"><MenuIcon icon={item.icon} /></span>
                )}
                <span className="min-w-0">{item.label}</span>
              </a>
            );
        }
      })}
    </div>
  );
}
