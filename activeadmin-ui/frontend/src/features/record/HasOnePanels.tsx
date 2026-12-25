import { useEffect, useState } from 'react';
import { endpoint, request, type Resource, type Row } from '../../api/api';
import { href } from '../../app/route';
import { Value } from '../../fields';
import { FieldCaption } from '../../fields/widgets/FieldHints';
import { t } from '../../lib/i18n';
import FieldGrid from './FieldGrid';
import { rowClass } from './layout';
import { withTrail } from './relatedTrail';
import { segment } from '../../lib/ids.ts';

type Result = { record: Row | null; can_create: boolean };

function HasOnePanel({ resource, child, foreignKey, id, trail }: {
  resource: Resource;
  child: Resource;
  foreignKey: string;
  id?: string;
  trail: string[];
}) {
  const [result, setResult] = useState<Result>();
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!id) return;
    let current = true;
    setResult(undefined);
    setFailed(false);
    request<Result>(`${endpoint(resource, id)}/has_one/${child.name}/${foreignKey}`)
      .then((data) => { if (current) setResult(data); })
      .catch(() => { if (current) setFailed(true); });
    return () => { current = false; };
  }, [resource, child.name, foreignKey, id, attempt]);

  const label = { resource: child.label };
  const childPath = href(child.name);
  const childTrail = [...trail, `${resource.name}/${segment(id!)}/${foreignKey}`];
  const row = result?.record;
  const fields = row ? child.fields.filter((field) =>
    field.on_show && !field.focal_of && field.key !== foreignKey && !row._hidden?.includes(field.key) && !row._blank?.includes(field.key),
  ) : [];
  const newSearch = new URLSearchParams({ [foreignKey]: id ?? '', from: resource.name });
  return (
    <section className="mt-5 max-w-7xl space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-semibold">{child.label}</h2>
        {row ? (
          <div className="flex gap-2">
            <a className="btn" href={withTrail(`${childPath}/${segment(row.id)}`, childTrail)}>{t('has_one.view', label)}</a>
            {(row._can ?? child.can).update && (
              <a className="btn" href={withTrail(`${childPath}/${segment(row.id)}/edit`, childTrail)}>{t('has_one.edit', label)}</a>
            )}
          </div>
        ) : result?.can_create && (
          <a className="btn-primary" href={withTrail(`${childPath}/new?${newSearch}`, childTrail)}>{t('has_one.create', label)}</a>
        )}
      </div>
      {row ? (
        <div className="card">
          <FieldGrid fields={fields}>
            {(field, stacked) => (
              <dl className={`${rowClass(stacked)} text-sm`}>
                <dt className="font-medium text-slate-500"><FieldCaption field={field} /></dt>
                <dd><Value field={field} row={row} recordUrl={endpoint(child, row.id)} large copy="detail" /></dd>
              </dl>
            )}
          </FieldGrid>
        </div>
      ) : (
        <div className="card p-4 text-sm text-slate-600">
          {!id ? t('has_one.save_first') : failed
            ? <button type="button" className="btn" onClick={() => setAttempt(attempt + 1)}>{t('actions.retry')}</button>
            : result ? t('has_one.empty') : <span role="status">{t('app.loading')}</span>}
        </div>
      )}
    </section>
  );
}

export default function HasOnePanels({ resource, resources, id, trail }: {
  resource: Resource;
  resources: Resource[];
  id?: string;
  trail: string[];
}) {
  return resource.has_one?.map(({ resource: name, key }) => {
    const child = resources.find((entry) => entry.name === name);
    return child && <HasOnePanel key={`${id ?? 'new'}/${name}/${key}`} {...{ resource, child, id, trail }} foreignKey={key} />;
  });
}
