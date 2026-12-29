import KeyHint from '../../components/KeyHint';
import { flush } from '../../lib/undo';
import { ResourceCards } from '../dashboard/Dashboard';
import PageTitle from '../../components/PageTitle';
import ResourceAccent from '../../components/ResourceAccent';
import Icon from '../../components/Icon';
import DiscreetInformation from './DiscreetInformation';
import RecordPicture from './RecordPicture';
import Crumbs from '../../components/Crumbs';
import EditorLink from '../../components/EditorLink';
import { useEffect, useRef, useState } from 'react';
import Actions, { actionsOn, offeredActions } from '../actions/Actions';
import PageToolbar, { namedActions } from '../../components/PageToolbar';
import { around, recall } from '../list/browse';
import { type Field, type NoticeContent, ApiError, endpoint, request, session, type Resource, type Row, titleOf } from '../../api/api';
import useConfirm from '../../components/useConfirm';
import { LoadFailed } from '../../pages/ErrorPage';
import { Value } from '../../fields';
import { FieldCaption } from '../../fields/widgets/FieldHints';
import History from './History';
import Versions from './Versions';
import { recordMessage, t } from '../../lib/i18n';
import { holdDelete } from '../list/holdDelete';
import { deleteImpact } from '../list/deleteImpact';
import { recordFailure } from './recordFailure';
import List from '../list/List';
import RelatedPanel from './RelatedPanel';
import AssociationTable from './AssociationTable';
import HasOnePanels from './HasOnePanels';
import Neighbors from './Neighbors';
import { listPage } from '../list/listUrl';
import Callouts from '../../components/Callouts';
import Notice from '../../components/Notice';
import FieldGrid from './FieldGrid';
import { rowClass } from './layout';
import FieldCards from './FieldCards';
import Sections, { PanelsAbove } from './Sections';
import LazyTab from './LazyTab';
import TrashButtons from '../list/TrashButtons';
import { go, href } from '../../app/route';
import type { RecordParent } from '../../app/place';
import { nestedRecord, withTrail } from './relatedTrail';
import { useRelatedBreadcrumbs } from './useRelatedBreadcrumbs';
import Slots from '../slots/Slots';
import RecordTabs from '../developer/RecordTabs';
import UpdatesBar from '../realtime/UpdatesBar';
import { useRealtime } from '../realtime/useRealtime';
import { segment } from '../../lib/ids.ts';

type Props = {
  resource: Resource; resources: Resource[]; id: string; query: string; onError: (e: unknown) => void;
  parentRecord?: RecordParent;
  pane?: { edit: () => void; changed: (message: NoticeContent) => void };
};

export default function Show({ resource, resources, id, query, onError, pane, parentRecord }: Props) {
  const [row, setRow] = useState<Row>();
  const [revision, setRevision] = useState(0);
  const [notice, setNotice] = useState<NoticeContent>('');
  const base = href(resource.name);
  // The list this record was opened from, if it's among what that showed.
  const [trail] = useState(() => {
    const kept = parentRecord ? undefined : recall(resource.name);
    return kept && around(kept, id) ? kept : undefined;
  });
  const list = trail ? `${base}${trail.address && `?${trail.address}`}` : listPage(resource.name);
  const nested = parentRecord && nestedRecord(resource, id, parentRecord);
  const related = useRelatedBreadcrumbs(resource.name, id, nested?.query ?? query, resources);
  const back = nested?.back ?? related.parent ?? list;
  const heading = titleOf(resource, id, row);
  const recordUrl = endpoint(resource, id);
  // Nothing is offered until it's known what this record allows.
  const can = row && (row._can ?? resource.can);

  // Why there's no record to show.
  const [failed, setFailed] = useState<Error>();

  // Someone else changed the record since it was asked for.
  const [outdated, setOutdated] = useState(false);
  const heard = useRef(0);
  const asOf = useRef(0);
  useRealtime(resource.name, row && [row.id], (told) => {
    if (told !== 'stale' && !told.includes(String(row!.id))) return;
    heard.current++;
    setOutdated(true);
  }, asOf);

  const load = () => {
    setFailed(undefined);
    const before = heard.current;
    const started = performance.now();
    request<Row>(`${nested?.url ?? recordUrl}?cards=1&defer_tabs=1`)
      .then((record) => {
        asOf.current = started;
        setRow(record);
        if (heard.current === before) setOutdated(false);
        setRevision((value) => value + 1);
      })
      .catch((e: Error) => {
        const status = e instanceof ApiError ? e.status : 0;
        // Signed out; or a passing failure to reload what's already shown.
        if (status === 401 || (row && status !== 403 && status !== 404)) onError(e);
        else setFailed(e);
      });
  };
  useEffect(load, []);

  const { dialog, ask } = useConfirm();

  const done = (message: NoticeContent) => {
    if (pane) pane.changed(message);
    else setNotice(message);
    load();
  };
  const removed = (message: NoticeContent = '') => {
    if (pane) pane.changed(message);
    else go(back, message);
  };

  const remove = () => {
    const question = resource.trash ? 'list.confirm_trash' : 'list.confirm_delete';
    ask({
      label: t('actions.delete'),
      text: t(question, { id, name: heading }),
      details: deleteImpact(resource, [id]),
      danger: true,
      onYes: () => {
        const message = recordMessage(resource.name, resource.trash ? 'trashed' : 'deleted');
        // The message goes where Undo is, until the time to undo is up.
        if (resource.undo_seconds) {
          holdDelete(resource, [id], message, onError);
          return removed();
        }
        request(endpoint(resource, id), 'DELETE')
          .then(() => removed(message))
          .catch((error) => onError(recordFailure(resource.name, 'delete_failed', error)));
      },
    });
  };

  if (failed) {
    return (
      <>
        {/* What the action that removed the record had to say. */}
        <Notice message={notice} />
        <LoadFailed error={failed} list={listPage(resource.name)} onRetry={load} />
      </>
    );
  }

  const relatedSections = resource.has_many.flatMap(({ resource: name, key, lazy, attachable, can }) => {
    const child = resources.find((r) => r.name === name);
    if (!child) return [];
    const repeated = resource.has_many.some((other) => other.resource === name && other.key !== key);
    const field = repeated ? child.fields.find((f) => f.key === key) : undefined;
    return [{ child, name, key, lazy, attachable, can, id: `sm-related-${name}.${key}`, label: field ? `${child.label} · ${field.label}` : child.label }];
  });

  const deletable = !row?._trashed && can?.delete;
  const offered = row ? actionsOn(resource, 'show').filter((a) => !row._can?.actions || row._can.actions.includes(a.key)) : [];
  const deleteInMenu = deletable && offered.length > 1;
  const Heading = pane ? 'h2' : 'h1';
  const visibleFields = (fields: Field[], record: Row) => fields.filter((field) =>
    field.on_show && !field.focal_of && !field.association_table && !record._hidden?.includes(field.key) && !record._blank?.includes(field.key),
  );
  const renderFields = (fields: Field[], record: Row, side?: boolean) => (
    <dl>
      <FieldGrid fields={fields} side={side}>
        {(f, stacked) => (
          <div className={`${rowClass(stacked)} text-sm`}>
            <dt className="font-medium text-slate-500"><FieldCaption field={f} /></dt>
            <dd><Value field={f} row={record} recordUrl={recordUrl} large copy="detail" /></dd>
          </div>
        )}
      </FieldGrid>
    </dl>
  );

  return (
    <>
      <UpdatesBar shown={outdated} onRefresh={() => {
        setOutdated(false);
        load();
      }} />
      {!pane && <>
        <Crumbs links={nested ? related.links : [...related.links, { href: list, label: resource.label }]} current={heading} />
        <PageTitle text={heading} />
      </>}
      {row && <PanelsAbove resource={resource} linked={!pane} status={row._sections} fields={visibleFields(resource.fields, row)}
        render={(fields) => renderFields(fields, row)} />}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-3">
            <RecordPicture image={row?._images?.avatar} recordUrl={recordUrl} kind="avatar" className="size-12 rounded-full object-cover" />
            <Heading className="text-xl font-semibold">
              {resource.color && <><ResourceAccent color={resource.color} />{' '}</>}
              {heading}
            </Heading>
          </div>
        </div>
        <DiscreetInformation row={row} />
        <div className="flex flex-wrap items-center gap-2">
          <PageToolbar
            controls={resource.show_controls}
            defaults={['back', 'neighbors', 'divider', 'delete', 'editor', 'public_page', 'trash_actions', 'actions', 'duplicate', 'impersonate', 'edit']}
            buttons={{
              impersonate: row && !row._trashed && row._can?.impersonate && (
                <button type="button" className="btn" onClick={() => {
                  flush().then(() => request<{ token: string }>(`${recordUrl}/impersonate`, 'POST'))
                    .then(({ token }) => {
                      session.beginImpersonation(token);
                      location.assign(href());
                    })
                    .catch(onError);
                }}>
                  {t('impersonate.start')}
                </button>
              ),
              back: pane
                ? <a href={`${base}/${segment(id)}`} className="btn">{t('split_view.open_record')}</a>
                : <a href={back} className="btn"><Icon name="back" />{t(nested ? 'actions.back_parent' : 'actions.back')}</a>,
              neighbors: !pane && trail && !related.parent && <Neighbors resource={resource} id={id} trail={trail} onError={onError} />,
              divider: <span aria-hidden="true" className="mx-1 h-5 w-px bg-slate-200" />,
              delete: deletable && (resource.show_controls || !deleteInMenu) && (
                <button type="button" className="btn-danger" onClick={remove}>
                  <Icon name="trash" />{t('actions.delete')}
                </button>
              ),
              editor: row && resource.editor_url && <EditorLink url={resource.editor_url} />,
              public_page: row?._public_url && (
                <a href={row._public_url} target="_blank" rel="noopener noreferrer" className="btn">
                  <Icon name="globe" />{t('actions.public_page')}
                </a>
              ),
              trash_actions: row?._trashed && (
                <TrashButtons resource={resource} name={heading} ids={[row.id]}
                  can={row._can ?? { restore: resource.can.update, delete: resource.can.delete }}
                  onDone={(gone, message) => {
                    if (gone) removed(message);
                    else if (pane) done(message ?? '');
                    else load();
                  }}
                  onError={onError}
                />
              ),
              actions: row && !row._trashed && (
                <Actions resource={resource} ids={[row.id]} view="show" only={row._can?.actions}
                  exclude={namedActions(resource.show_controls)} onDone={done} onError={onError}
                  last={!resource.show_controls && deleteInMenu && (
                    <button type="button" className="menu-item flex items-center gap-2 text-red-700" onClick={remove}>
                      <Icon name="trash" />{t('actions.delete')}
                    </button>
                  )}
                />
              ),
              duplicate: row && !row._trashed && resource.duplicate && (
                <a href={withTrail(`${base}/new?copy=${encodeURIComponent(id)}`, related.trail)} className="btn">
                  <Icon name="copy" />{t('actions.duplicate')}
                </a>
              ),
              edit: !row?._trashed && can?.update && (pane ? (
                <button type="button" data-hotkey="edit" onClick={pane.edit} className="btn-primary">
                  <Icon name="edit" />{t('actions.edit')} <KeyHint action="edit" />
                </button>
              ) : (
                <a data-hotkey="edit" href={nested ? `${nested.path}/edit` : withTrail(`${base}/${segment(id)}/edit`, related.trail)} className="btn-primary">
                  <Icon name="edit" />{t('actions.edit')} <KeyHint action="edit" />
                </a>
              )),
            }}
            action={(key) => row && !row._trashed && offeredActions(resource, 'show', undefined, false, row._can?.actions).some(a => a.key === key)
              ? <Actions resource={resource} ids={[row.id]} view="show" only={row._can?.actions} actionKey={key} portal
                  onDone={done} onError={onError} />
              : null}
          />
        </div>
      </div>
      <RecordPicture image={row?._images?.cover} recordUrl={recordUrl} kind="cover" large
        className="mb-4 h-36 w-full rounded-lg object-cover sm:h-56" />
      {resource.description && <p className="mb-3 text-sm wrap-anywhere text-slate-600">{resource.description}</p>}
      {dialog}
      <Notice message={notice} />
      <RecordTabs url={resource.raw ? recordUrl : undefined} revision={revision} onError={onError}>
        <Callouts all={resource.callouts} scope={resource.name} holding={row?._callouts} />
        <ResourceCards cards={row?._cards} />
        {row?._trashed && (
          <p className="mb-4 rounded-md border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900">
            {t('list.in_trash')}
          </p>
        )}
        {row && <Slots resource={resource} place="show_before_fields" subject={row} />}
        {row && (
          <Sections
            resource={resource}
            linked={!pane}
            relatedSections={relatedSections}
            status={row._sections}
            revision={revision}
            fields={visibleFields(resource.fields, row)}
            render={(fields, side) => renderFields(fields, row, side)}
            renderDeferred={(fields, index, manual) => (
              <LazyTab key={revision} url={`${recordUrl}/tabs/${index}`} manual={manual} onError={onError}
                render={(tab) => {
                  const visible = visibleFields(fields, tab);
                  return visible.length
                    ? <FieldCards resource={resource} fields={visible} render={(inside) => renderFields(inside, tab)} />
                    : <p className="card text-sm text-slate-600">{t('record_tabs.empty')}</p>;
                }} />
            )}
          />
        )}
        {row && <Slots resource={resource} place="show_after_fields" subject={row} />}
        {row &&
          relatedSections.map(({ child, name, key, id: anchor, lazy, attachable, can }) => (
            <section key={anchor} id={resource.section_nav ? anchor : undefined} tabIndex={resource.section_nav ? -1 : undefined} className="mt-5">
              <RelatedPanel
                lazy={lazy}
                preference={JSON.stringify([resource.name, name, key])}
                label={child.label}
              >
                <List
                  resource={child}
                  resources={resources}
                  related={{ url: `${endpoint(resource, id)}/has_many/${name}/${key}`, key, from: resource.name, id, parentLabel: heading, trail: [...related.trail, `${resource.name}/${segment(id)}/${key}`], attachable: attachable && !row._trashed, can }}
                  headingInPanel={lazy}
                  onError={onError}
                />
              </RelatedPanel>
            </section>
          ))}
        {row && resource.fields.flatMap((field) => {
          if (!field.association_table || row._hidden?.includes(field.key)) return [];
          const target = resources.find((resource) => resource.name === field.target?.resource);
          return target ? [<AssociationTable key={`${id}/${field.key}`} {...{ field, resource, target, id, onError }} />] : [];
        })}
        {row && !row._trashed && <HasOnePanels resource={resource} resources={resources} id={id} trail={related.trail} />}
        {row && resource.versions && (
          <Versions
            resource={resource}
            record={row}
            id={id}
            version={row}
            canRestore={row._can?.update ?? resource.can.update}
            onRestored={() => done(t('versions.restored'))}
            onError={onError}
          />
        )}
        {row && (resource.history || (resource.comments && !row._trashed)) && (
          <History resource={resource} record={row} id={id} version={row} showComments={!!resource.comments && !row._trashed}
            onReverted={load} onError={onError} />
        )}
      </RecordTabs>
    </>
  );
}
