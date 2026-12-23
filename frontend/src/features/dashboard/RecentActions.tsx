import { shortId, type RecentAction } from '../../api/api';
import { href } from '../../app/route';
import { moment } from '../../fields';
import { t } from '../../lib/i18n';
import { recentRuns } from './recentRuns';
import { segment } from '../../lib/ids.ts';

const knownActions = new Set(['create', 'update', 'delete', 'restore', 'force_delete', 'action']);

export default function RecentActions({ items, empty }: { items: RecentAction[]; empty: string }) {
  return items.length === 0 ? <p className="mt-2 text-sm text-slate-500">{empty}</p> : (
    <ol className="mt-2 divide-y divide-slate-100 text-sm">
      {recentRuns(items).map(({ item: { key, record, title, resource, resource_label, action, label, at }, times }) => (
        <li key={key} className="flex flex-wrap justify-between gap-x-3 py-2">
          <div className="min-w-0">
            <a href={href(`${resource}/${segment(record)}`)} className="font-medium text-brand-700 underline-offset-2 hover:underline">
              {title ?? `#${shortId(record)}`}
            </a>
            <p className="text-slate-500">
              {resource_label} · {knownActions.has(action) ? t(`history.${action}`, { action: label ?? '' }) : t('dashboard.recent_action_other')}
              {times > 1 && <span className="ms-1 tabular-nums">×{times}</span>}
            </p>
          </div>
          <time dateTime={at} className="text-slate-500">{moment(at)}</time>
        </li>
      ))}
    </ol>
  );
}
