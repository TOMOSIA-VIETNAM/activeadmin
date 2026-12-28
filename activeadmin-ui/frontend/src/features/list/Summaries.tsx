import type { Field, ListSummaries } from '../../api/api';
import { locale, t } from '../../lib/i18n';
import { showNumber } from '../../lib/numbers';
import { columnVisibility } from './layout';

const views = ['page', 'all'] as const;
type View = typeof views[number];
type Props = { columns: Field[]; data?: ListSummaries };

function Figures({ field, data, view }: { field: Field; data: ListSummaries; view: View }) {
  const measures = data[field.key];
  return field.summaries?.map((measure) => {
    const result = measures?.[measure];
    if (!result) return null;
    const value = result[view];
    return (
      <div key={measure} className="flex justify-between gap-2">
        <dt>{t(`list_summary.${measure}`)}</dt>
        <dd className="tabular-nums">{value === null ? '—' : showNumber(value, locale(), { maximumFractionDigits: 6 })}</dd>
      </div>
    );
  });
}

export function TableSummaries({ columns, data, controlsLeft, selectable, showIdentifier }: Props & {
  controlsLeft: boolean;
  selectable: boolean;
  showIdentifier: boolean;
}) {
  if (!data || !columns.some((field) => field.key in data)) return null;
  const beforeColumns = Number(selectable) + Number(showIdentifier);
  // A checkbox or an id alone is too narrow to hold the words.
  const leading = controlsLeft ? 1 + beforeColumns : beforeColumns === 2 ? 2 : 0;
  return (
    <tfoot className="divide-y divide-slate-200 border-t border-slate-200 bg-slate-50 text-xs">
      {views.map((view) => (
        <tr key={view}>
          {/* The label leads the row, under the checkbox and the id: the controls' own column can be very narrow, or far off to the right. */}
          {leading ? <th scope="row" colSpan={leading} className="px-3 py-2 text-start">{t(`list_summary.${view}`)}</th> : <>
            {selectable && <td />}
            {showIdentifier && <td />}
          </>}
          {columns.map((field) => (
            <td key={field.key} className={`${columnVisibility(field)} px-3 py-2 align-top`}>
              <dl><Figures field={field} data={data} view={view} /></dl>
            </td>
          ))}
          {!controlsLeft && (leading ? <td /> : <th scope="row" className="px-3 py-2 text-start">{t(`list_summary.${view}`)}</th>)}
        </tr>
      ))}
    </tfoot>
  );
}

export function CardSummaries({ columns, data }: Props) {
  if (!data) return null;
  const fields = columns.filter((field) => field.key in data);
  if (!fields.length) return null;
  return (
    <div className="space-y-2 border-t border-slate-200 p-3 text-sm">
      {views.map((view) => (
        <section key={view} aria-label={t(`list_summary.${view}`)}>
          <h3 className="font-medium">{t(`list_summary.${view}`)}</h3>
          {fields.map((field) => (
            <div key={field.key} className="mt-1">
              <h4 className="text-xs text-slate-600">{field.label}</h4>
              <dl><Figures field={field} data={data} view={view} /></dl>
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}
