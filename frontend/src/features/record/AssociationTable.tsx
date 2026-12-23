import { useEffect, useEffectEvent, useId, useState } from 'react';
import { ApiError, endpoint, type Choice, type Field, type List, request, type Resource } from '../../api/api';
import { href } from '../../app/route';
import Dialog from '../../components/Dialog';
import FieldError from '../../components/FieldError';
import Notice from '../../components/Notice';
import useConfirm from '../../components/useConfirm';
import { Input, Value } from '../../fields';
import { FieldCaption } from '../../fields/widgets/FieldHints';
import RecordSelect from '../../fields/widgets/RecordSelect';
import { nameOf } from '../../fields/values/choices';
import { t } from '../../lib/i18n';
import Pager from '../list/Pager';
import { segment } from '../../lib/ids.ts';

type LinkedRow = Choice & { pivot: Record<string, unknown> };
export type Page = Omit<List, 'rows' | 'total_pages'> & { rows: LinkedRow[]; fields: Field[]; editable: boolean; total_pages: number };

type Props = {
  field: Field;
  resource: Resource;
  target: Resource;
  id: string;
  onError: (error: unknown) => void;
};

export default function AssociationTable({ field, resource, target, id, onError }: Props) {
  const url = `${endpoint(resource, id)}/many_to_many/${encodeURIComponent(field.key)}`;
  const title = useId();
  const [text, setText] = useState('');
  const [search, setSearch] = useState('');
  const [page, setPage] = useState(1);
  const [size, setSize] = useState(String(target.per_page));
  const [version, refresh] = useState(0);
  const [data, setData] = useState<Page>();
  const [notice, setNotice] = useState('');
  const [editing, setEditing] = useState<LinkedRow | 'attach'>();
  const { ask, dialog } = useConfirm();
  const failed = useEffectEvent(onError);

  useEffect(() => {
    let stale = false;
    const params = new URLSearchParams({ q: search, page: String(page), per_page: size });
    request<Page>(`${url}?${params}`).then((result) => {
      if (stale) return;
      if (!result.rows.length && result.page > result.total_pages) {
        setPage(result.total_pages);
      } else {
        setData(result);
      }
    }, (error) => {
      if (!stale) failed(error);
    });
    return () => { stale = true; };
  }, [url, search, page, size, version]);

  const done = (message: string) => {
    setEditing(undefined);
    setNotice(message);
    refresh((current) => current + 1);
  };
  const detach = (row: LinkedRow) => ask({
    label: t('related_panel.detach'),
    text: t('association_table.confirm_detach', { record: nameOf(row) }),
    onYes: () => {
      request(`${url}/members/${segment(row.id)}`, 'DELETE')
        .then(() => done(t('related_panel.detached')), onError);
    },
  });

  return (
    <section aria-labelledby={title} className="mt-5">
      {dialog}
      {data?.editable && editing && <MemberForm
        url={url} row={editing === 'attach' ? undefined : editing} fields={data.fields}
        onClose={() => setEditing(undefined)} onError={onError}
        onDone={() => done(t(editing === 'attach' ? 'related_panel.attached' : 'association_table.updated'))}
      />}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h2 id={title} className="text-lg font-semibold">{field.label}</h2>
        {data?.editable && <button type="button" className="btn" onClick={() => setEditing('attach')}>
          {t('related_panel.attach')}
        </button>}
      </div>
      <Notice key={version} message={notice} />
      <div className="card">
        <form className="flex gap-2 border-b border-slate-200 p-3" onSubmit={(event) => {
          event.preventDefault();
          setPage(1);
          setSearch(text.trim());
        }}>
          <input type="search" className="input min-w-0 sm:max-w-xs" aria-label={t('list.search')}
            value={text} onChange={(event) => setText(event.target.value)} />
          <button type="submit" className="btn">{t('list.search')}</button>
        </form>
        {!data ? <p role="status" className="p-3">{t('app.loading')}</p> : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-start text-sm">
                <thead className="border-b border-slate-200 bg-slate-50">
                  <tr>
                    <th scope="col" className="px-3 py-2">{target.label}</th>
                    {data.fields.map((attribute) => <th key={attribute.key} scope="col" className="px-3 py-2">{attribute.label}</th>)}
                    {data.editable && <th scope="col" className="px-3 py-2"><span className="sr-only">{t('association_table.controls')}</span></th>}
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {data.rows.map((row) => (
                    <tr key={row.id}>
                      <th scope="row" className="px-3 py-2 font-medium">
                        <a className="text-brand-700 hover:underline" href={href(`${target.name}/${segment(row.id)}`)}>{nameOf(row)}</a>
                      </th>
                      {data.fields.map((attribute) => <td key={attribute.key} className="px-3 py-2">
                        <Value field={attribute} row={{ id: row.id, ...row.pivot }} recordUrl={url} />
                      </td>)}
                      {data.editable && <td className="px-3 py-2">
                        <div className="flex flex-wrap justify-end gap-2">
                          {data.fields.length > 0 && <button type="button" className="btn" onClick={() => setEditing(row)}>
                            {t('actions.edit')}
                          </button>}
                          <button type="button" className="btn" onClick={() => detach(row)}>{t('related_panel.detach')}</button>
                        </div>
                      </td>}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {!data.rows.length && <p className="p-3 text-slate-500">{t('list.empty')}</p>}
            <Pager resource={target} data={data} perPage={size} onPerPage={(next) => {
              setSize(next);
              setPage(1);
            }} onPage={setPage} />
          </>
        )}
      </div>
    </section>
  );
}

function MemberForm({ url, row, fields, onClose, onDone, onError }: {
  url: string;
  row?: LinkedRow;
  fields: Field[];
  onClose: () => void;
  onDone: () => void;
  onError: Props['onError'];
}) {
  const [record, setRecord] = useState('');
  const [values, setValues] = useState<Record<string, unknown>>(() => row?.pivot ??
    Object.fromEntries(fields.filter((field) => field.default !== null).map((field) => [field.key, field.default])));
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<ApiError>();
  const action = row ? 'actions.save' : 'related_panel.attach';
  const failed = (error: unknown) => {
    if (error instanceof ApiError) setError(error);
    else onError(error);
  };
  const save = () => {
    if (saving || (!row && !record)) return;
    setSaving(true);
    setError(undefined);
    const target = row ? `${url}/members/${segment(row.id)}` : `${url}/members`;
    request(target, row ? 'PATCH' : 'POST', row ? values : { id: record, values })
      .then(onDone, failed).finally(() => setSaving(false));
  };
  return (
    <Dialog title={t(row ? 'association_table.edit' : 'association_table.attach')}
      submit={t(action)} submitDisabled={saving || (!row && !record)} preventCancel={saving}
      onSubmit={save} onCancel={() => { if (!saving) onClose(); }}>
      {row ? <p>{nameOf(row)}</p> : <RecordSelect alwaysSearch id="pivot-record"
        url={`${url}/options`} label={t('related_panel.find_record')} value={record}
        onChange={setRecord} none={t('form.choose')} className="input" onError={failed} />}
      {fields.map((field) => (
        <div key={field.key}>
          <label htmlFor={field.key} className="mb-1 block font-medium"><FieldCaption field={field} /></label>
          <Input field={field} value={values[field.key]} onChange={(value) => setValues((current) => ({ ...current, [field.key]: value }))}
            choicesUrl="" uploadUrl="" onError={failed} />
          <FieldError message={error?.fields[field.key]} />
        </div>
      ))}
      {error && !fields.some((field) => error.fields[field.key]) && <FieldError message={error.message} />}
    </Dialog>
  );
}
