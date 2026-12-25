import { endpoint, request, type Id, type Resource } from '../../api/api';
import type { ConfirmDetails } from '../../components/useConfirm';
import { t } from '../../lib/i18n';

export type Impact = {
  items: { resource: string; count: number }[];
  restricted: boolean;
};

export function deleteImpact(resource: Resource, ids: Id[], forever = false): ConfirmDetails | undefined {
  if (resource.trash && !forever) return undefined;
  return {
    loading: <p role="status" className="text-slate-500">{t('delete_impact.loading')}</p>,
    failed: <p role="status" className="text-slate-600">{t('delete_impact.unavailable')}</p>,
    async load() {
      const { items, restricted } = await request<Impact>(`${endpoint(resource)}/delete-impact`, 'POST', { ids, forever });
      if (!items.length && !restricted) return null;
      return <div role="status" className="space-y-2 rounded-md border border-amber-200 bg-amber-50 p-3 text-amber-900">
        <p className="font-medium">{t('delete_impact.referenced')}</p>
        {!!items.length && <ul className="list-disc ps-5">
          {items.map((item, index) => <li key={index}>{t('delete_impact.count', item)}</li>)}
        </ul>}
        {restricted && <p>{t('delete_impact.restricted')}</p>}
      </div>;
    },
  };
}
