import { useEffect, useEffectEvent, useState } from 'react';
import { ApiError, endpoint, type Field, type List, request, type Resource, type Row, shortId, titleOf } from '../../api/api';
import { href } from '../../app/route';
import { Value } from '../../fields';
import { FieldCaption } from '../../fields/widgets/FieldHints';
import { t } from '../../lib/i18n';
import { relatedRecordPath, withTrail } from '../record/relatedTrail';
import Pager from './Pager';
import { segment } from '../../lib/ids.ts';

type Props = {
  id: string;
  row: Row;
  resource: Resource;
  resources: Resource[];
  trail: string[];
  onError: (error: unknown) => void;
};

/** Fetches only for mounted panels; a stale response cannot restore a closed panel. */
function useExpansionData<T>(url: string, onError: Props['onError']) {
  const [result, setResult] = useState<{ url: string; data?: T }>();
  const [retry, setRetry] = useState(0);
  const report = useEffectEvent(onError);
  useEffect(() => {
    let active = true;
    request<T>(url).then(data => {
      if (active) setResult({ url, data });
    }).catch(error => {
      if (!active) return;
      if (error instanceof ApiError && error.status === 401) report(error);
      else setResult({ url });
    });
    return () => { active = false; };
  }, [url, retry]);
  return {
    data: result?.url === url ? result.data : undefined,
    waiting: result?.url !== url,
    reload: () => { setResult(undefined); setRetry(value => value + 1); },
  };
}

function LoadState({ waiting, reload }: { waiting: boolean; reload: () => void }) {
  return waiting ? <p role="status">{t('app.loading')}</p> : (
    <div className="flex flex-wrap items-center gap-2">
      <p role="alert">{t('row_expansion.load_failed')}</p>
      <button type="button" className="btn" onClick={reload}>{t('actions.retry')}</button>
    </div>
  );
}

function Details({ url, onError }: { url: string; onError: Props['onError'] }) {
  const state = useExpansionData<{ fields: Field[]; row: Row }>(`${url}/expansion`, onError);
  if (!state.data) return <LoadState {...state} />;
  const { fields, row } = state.data;
  return fields.length ? (
    <dl className="grid gap-3 sm:grid-cols-2">
      {fields.map(field => (
        <div key={field.key} className="min-w-0 wrap-anywhere">
          <dt className="font-medium text-slate-600"><FieldCaption field={field} /></dt>
          <dd><Value field={field} row={row} recordUrl={url} large /></dd>
        </div>
      ))}
    </dl>
  ) : <p className="text-slate-600">{t('preview.empty')}</p>;
}

function Children({ url, child, foreignKey, trail, onError }: {
  url: string; child: Resource; foreignKey: string; trail: string[]; onError: Props['onError'];
}) {
  const [{ page, perPage, cursor }, setPaging] = useState({ page: 1, perPage: String(child.per_page), cursor: '' });
  const state = useExpansionData<List>(`${url}?page=${page}&per_page=${perPage}${cursor && `&cursor=${cursor}`}`, onError);
  const fields = child.fields.filter(field => field.on_index && field.key !== foreignKey &&
    !['heading', 'preview', 'hidden', 'password'].includes(field.kind));
  return (
    <section className="min-w-0 space-y-2">
      <h3 className="font-semibold">{child.label}</h3>
      {!state.data ? <LoadState {...state} /> : (
        <div className="overflow-x-auto rounded-md border border-slate-200 bg-white">
          <table className="w-full text-start">
            <caption className="sr-only">{child.label}</caption>
            <thead>
              <tr>
                <th scope="col" className="px-3 py-2">{t('row_expansion.record')}</th>
                {fields.map(field => <th key={field.key} scope="col" className="px-3 py-2"><FieldCaption field={field} /></th>)}
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {state.data.rows.length === 0 && <tr><td colSpan={fields.length + 1} className="p-3">{t('list.empty')}</td></tr>}
              {state.data.rows.map(row => (
                <tr key={row.id}>
                  <td className="px-3 py-2">
                    <a className="font-medium text-brand-700 hover:underline"
                      href={row._record_resource ? withTrail(href(`${row._record_resource}/${segment(row.id)}`), trail) : relatedRecordPath(child, row.id, trail)}>
                      {titleOf(child, row.id, row)}
                    </a>
                  </td>
                  {fields.map(field => (
                    <td key={field.key} className="px-3 py-2">
                      {!row._hidden?.includes(field.key) && <Value field={field} row={row} recordUrl={endpoint(child, row.id)} />}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
          <Pager resource={{ ...child, infinite_scroll: false }} data={state.data} perPage={perPage}
            onPage={next => setPaging({ page: next, perPage, cursor: '' })}
            onCursor={next => setPaging({ page: 1, perPage, cursor: next })}
            onPerPage={size => setPaging({ page: 1, perPage: size, cursor: '' })} />
        </div>
      )}
    </section>
  );
}

export default function ExpandedRow({ id, row, resource, resources, trail, onError }: Props) {
  const url = endpoint(resource, row.id);
  return (
    <div id={id} role="region" aria-label={t('row_expansion.region', { id: shortId(row.id) })}
      data-row-control className="space-y-4 bg-slate-50 p-3 text-sm">
      {resource.expand_row && <Details {...{ url, onError }} />}
      {resource.has_many.flatMap(({ resource: name, key, expandable_on_index }) => {
        const child = expandable_on_index && resources.find(candidate => candidate.name === name);
        if (!child) return [];
        return <Children key={`${name}/${key}`} child={child} foreignKey={key}
          url={`${url}/has_many/${name}/${key}`}
          trail={[...trail, `${resource.name}/${segment(row.id)}/${key}`]} onError={onError} />;
      })}
    </div>
  );
}
