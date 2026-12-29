import KeyHint from '../../components/KeyHint';
import Callouts from '../../components/Callouts';
import PageTitle from '../../components/PageTitle';
import ResourceAccent from '../../components/ResourceAccent';
import PageToolbar from '../../components/PageToolbar';
import Notice from '../../components/Notice';
import { ActionLabel, offeredActions } from '../actions/Actions';
import Dialog from '../../components/Dialog';
import DiscreetInformation from './DiscreetInformation';
import { NestedEditors } from './NestedEditor';
import { clearDependents } from '../../fields/values/depends';
import Crumbs from '../../components/Crumbs';
import { lazy, Suspense, useRef, useState } from 'react';
import { type ActionParent, ApiError, endpoint, type Choice, type Field, request, type Row, titleOf } from '../../api/api';
import AffixButton from './AffixButton';
import FieldError from '../../components/FieldError';
import DerivedInput from '../../fields/widgets/DerivedInput';
import { FieldCaption, FieldHelp, NullValueHelp } from '../../fields/widgets/FieldHints';
import { focusField } from '../../fields/values/autofocus';
import { componentFor } from '../../fields/Custom';
import ErrorPage, { LoadFailed } from '../../pages/ErrorPage';
import { Input, Value } from '../../fields';
import { recordMessage, t } from '../../lib/i18n';
import { listPage } from '../list/listUrl';
import { withoutItemErrors } from '../../fields/values/repeater';
import FieldGrid from './FieldGrid';
import HasOnePanels from './HasOnePanels';
import { rowClass } from './layout';
import Sections, { PanelsAbove } from './Sections';
import Slots from '../slots/Slots';
import { readOnlyPreview } from './formValues';
import { type Props, useRecordForm } from './useRecordForm';

const FormSteps = lazy(() => import('./FormSteps'));

type CreateRecordDialogProps = Pick<Props, 'resource' | 'resources' | 'onError'> & {
  parent?: ActionParent & { label: string };
  onSave: (row: Row) => void | Promise<void>;
  onCancel: () => void;
};

/** Use the regular New form and return its saved row to the caller. */
export function CreateRecordDialog({ resource, resources, parent, onSave, onCancel, onError }: CreateRecordDialogProps) {
  const [saving, setSaving] = useState(false);
  const [failure, setFailure] = useState('');
  const unsaved = useRef<() => boolean>(() => false);
  const mayCancel = () => !unsaved.current() || window.confirm(t('form.leave'));
  const title = parent
    ? t('quick_create.related_title', { resource: resource.label, parent: parent.label })
    : t('quick_create.title', { resource: resource.label });
  return (
    <Dialog formless wide title={title} preventCancel={saving} mayCancel={mayCancel} onCancel={onCancel}
      onOpen={(dialog) => focusField(dialog.querySelector('form'))}>
      {failure && <p role="alert" className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-red-700">{failure}</p>}
      <Form
        resource={resource}
        resources={resources}
        query=""
        onError={(error) => {
          if (error instanceof ApiError && error.status === 401) onError(error);
          else setFailure(error instanceof Error ? error.message : String(error));
        }}
        embedded={{ parent, onSave, unsaved, onCancel: () => { if (mayCancel()) onCancel(); }, onSaving: (pending) => {
          if (pending) setFailure('');
          setSaving(pending);
        } }}
      />
    </Dialog>
  );
}


/** About as wide as what goes into them; the others take the whole column. */
const SIZES: Partial<Record<Field['kind'], string>> = {
  number: 'sm:max-w-56',
  date: 'sm:max-w-56',
  time: 'sm:max-w-56',
  money: 'sm:max-w-xs',
  datetime: 'sm:max-w-sm',
  color: 'sm:max-w-sm',
  password: 'sm:max-w-sm',
  select: 'sm:max-w-sm',
  belongs_to: 'sm:max-w-sm',
  many_to_many: 'sm:max-w-md',
  // As tall as a text box, so a tick sits level with its label.
  stamp: 'flex min-h-8 pointer-coarse:min-h-10 items-center',
  boolean: 'flex min-h-8 pointer-coarse:min-h-10 items-center',
};

/** An app's own component, and a row of radio buttons, keep the room. */
const sizeOf = (field: Field) =>
  componentFor(field)?.edit || (field.kind === 'select' && field.radio) ? undefined : SIZES[field.kind];


export default function Form({ resource, resources, query, id, start, onError, embedded, parentRecord }: Props) {
  const {
    controlId, fields, given, parent, copy, source, context, related, back, actionNotice, actionFlow, values,
    setValues, errors, setErrors, refusal, saving, pressing, quickCreate, setQuickCreate, attachForm, dialog,
    uploads, setUploads, nested, saved, title, theirs, setTheirs, pushed, gone, locked, press, shown, revisions,
    hiddenInputs, wizard, checking, canSave, lock, live, show, failed, load, automatic, manual,
    autosave, next, confirmSave, submit, changed,
  } = useRecordForm({ resource, resources, query, id, start, onError, embedded, parentRecord });

  if (failed) return <LoadFailed error={failed} list={listPage(resource.name)} onRetry={load} />;
  // Better said now than when saving.
  const allowed = id ? !saved || (saved._can ?? resource.can).update : resource.can.create;
  if (!allowed) {
    return (
      <ErrorPage title={saved?._trashed ? t('list.in_trash') : t('errors.not_allowed')}>
        {id && <a href={back} className="btn">{t('actions.view')}</a>}
        {!resource.singleton && <a href={listPage(resource.name)} className="btn">{t('actions.to_list')}</a>}
      </ErrorPage>
    );
  }

  const heading = resource.singleton
    ? resource.label
    : id
    ? title
      ? t('form.edit_record', { title })
      : t('form.edit_title', { resource: resource.label, id })
    : copy && title
      ? t('form.duplicate_title', { title })
      : t('form.new_title', { resource: resource.label });

  const selectedNewRecord = async (row: Row) => {
    if (!quickCreate) return;
    const { choicesUrl, field, select } = quickCreate;
    const params = new URLSearchParams({ created: String(row.id) });
    const url = `${choicesUrl}${choicesUrl.includes('?') ? '&' : '?'}${params}`;
    try {
      const choices = await request<Choice[]>(url);
      if (choices.some((choice) => String(choice.id) === String(row.id))) {
        select(String(row.id));
        setErrors((current) => {
          const next = { ...current };
          delete next[field];
          return next;
        });
      } else {
        setErrors((current) => ({ ...current, [field]: t('quick_create.unavailable') }));
      }
    } catch (error) {
      onError(error);
    } finally {
      setQuickCreate(undefined);
    }
  };

  const renderFields = (group: Field[], side?: boolean) => values && (
    <FieldGrid fields={group} side={side}>
      {(f, stacked) => (
        <div className={rowClass(stacked)}>
          <div className="pt-1.5 text-sm font-medium text-slate-700">
            {/* A saved password may be left blank. */}
            <FieldCaption field={f} htmlFor={readOnlyPreview(f) ? undefined : controlId(f.key)} required={!f.derivation && f.required && !locked.includes(f.key) && !(id && f.kind === 'password')} />
          </div>
          {/* The record it's being added to is settled. */}
          <fieldset
            className="min-w-0 max-w-3xl"
            disabled={parent !== undefined && given.includes(f)}
            data-field-autofocus={f.autofocus && !locked.includes(f.key) ? true : undefined}
          >
            {readOnlyPreview(f) && saved ? (
              <Value field={f} row={saved} recordUrl={endpoint(resource, id)} large />
            ) : locked.includes(f.key) ? (
              // As it's stored, whatever kind it is: there's nothing to type into.
              <div className="rounded-md bg-slate-100 px-3 py-2 text-sm text-slate-500">
                <Value field={f} row={saved!} recordUrl={endpoint(resource, id)} large />
              </div>
            ) : f.derivation ? (
              <DerivedInput
                field={f}
                controlId={controlId(f.key)}
                source={fields.find((parent) => parent.key === f.derivation?.source)}
                value={values[f.derivation.source]}
                saved={id ? saved : undefined}
                url={`${endpoint(resource)}/derive/${encodeURIComponent(f.key)}`}
                onError={onError}
              />
            ) : (
              <div key={revisions[f.key] ?? 0} className={sizeOf(f)}>
                <AffixButton field={f} busy={pressing === f.key} onPress={() => press(f)}>
                <Input
                  field={f}
                  controlId={controlId(f.key)}
                  record={values}
                  value={values[f.key]}
                  onChange={(v) => {
                    if (values[f.key] !== v) wizard?.changed(f.key);
                    setValues((c) => (c?.[f.key] === v ? c : clearDependents(fields.filter((other) => !locked.includes(other.key)), { ...c, [f.key]: v }, f.key)))
                  }}
                  onQuickCreate={embedded && !id ? undefined : (name, choicesUrl, select) => {
                    const target = resources.find((resource) => resource.name === name && resource.can.create);
                    if (target) setQuickCreate({ resource: target, field: f.key, choicesUrl, select });
                  }}
                  choicesUrl={`${endpoint(resource)}/options/${f.key}${id ? `?record=${encodeURIComponent(id)}` : ''}`}
                  uploadUrl={`${endpoint(resource)}/uploads/${f.key}`}
                  uploadRecord={id}
                  savedUrl={
                    // A list's files are asked for one by one, whatever else changed.
                    // A focal point is marked on its picture's file.
                    source && saved && (f.kind === 'files' || f.kind === 'repeater' || f.kind === 'blocks' || values[f.focal_of ?? f.key] === saved[f.focal_of ?? f.key])
                      ? `${endpoint(resource, source)}/files/${f.focal_of ?? f.key}`
                      : undefined
                  }
                  errors={errors}
                  onReshape={(path) => setErrors((e) => withoutItemErrors(path, e))}
                  onBusy={(busy) => setUploads((n) => n + (busy ? 1 : -1))}
                  onError={onError}
                />
                </AffixButton>
              </div>
            )}
            <FieldHelp field={f} />
            {!f.derivation && !locked.includes(f.key) && <NullValueHelp field={f} />}
            <FieldError message={errors[f.key]} />
            {changed.includes(f) && <p className="mt-1 text-sm text-amber-700">{t('conflict.field')}</p>}
          </fieldset>
        </div>
      )}
    </FieldGrid>
  );
  const conflict = theirs && (
    <div role={pushed ? undefined : 'alert'} className="rounded-md border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900">
      {!pushed && <p className="mb-1 font-medium">{recordMessage(resource.name, 'update_failed')}</p>}
      <p>{t('conflict.title')}</p>
      {changed.length > 0 && (
        <p className="mt-1">{t('conflict.changed', { fields: changed.map((f) => f.label).join(', ') })}</p>
      )}
      <div className="mt-3 flex flex-wrap gap-2">
        <button
          type="button"
          className="btn"
          onClick={() => {
            show(theirs);
            // The rows edited here have versions of their own to read again.
            nested.retry();
            setTheirs(undefined);
            autosave.resume();
          }}
        >
          {t('conflict.reload')}
        </button>
        <button type="button" className="btn" disabled={saving || uploads > 0 || nested.blocked} onClick={() => confirmSave(theirs._version)}>
          {t('conflict.overwrite')}
        </button>
      </div>
    </div>
  );
  const sections = { resource, fields: shown, status: id ? saved?._sections : undefined, linked: !embedded, render: renderFields };
  const pageTitle = (
    <div className="mb-3 flex flex-wrap items-center gap-x-3 gap-y-1">
      <h1 className="min-w-0 wrap-anywhere text-xl font-semibold">
        {resource.color && <><ResourceAccent color={resource.color} />{' '}</>}
        {heading}
      </h1>
      {id && <DiscreetInformation row={saved} />}
    </div>
  );
  return (
    <>
      {!embedded && <>
        <Crumbs
          links={
            resource.singleton
              ? []
              : [
                  ...related.links,
                  ...(context ? [] : [{ href: listPage(resource.name), label: resource.label }]),
                  ...(source ? [{ href: back, label: title ?? titleOf(resource, source) }] : []),
                ]
          }
          current={resource.singleton ? resource.label : t(id ? 'actions.edit' : copy ? 'actions.duplicate' : 'actions.new')}
        />
        <PageTitle text={heading} />
        {!(values && resource.header_after) && pageTitle}
      </>}
      {quickCreate && (
        <CreateRecordDialog resource={quickCreate.resource} resources={resources} onError={onError}
          onSave={selectedNewRecord} onCancel={() => setQuickCreate(undefined)} />
      )}
      <Callouts all={resource.callouts} scope={resource.name} holding={id ? saved?._callouts : undefined} />
      {dialog}
      {actionFlow.form}
      <Notice message={actionNotice} />
      {lock.heldBy !== undefined && (
        <div role="alert" className="mb-3 flex flex-wrap items-center gap-3 rounded-md border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
          <span>{lock.heldBy ? t('lock.held_by', { name: lock.heldBy }) : t('lock.held')}</span>
          <button type="button" className="btn" onClick={lock.takeOver}>{t('lock.take_over')}</button>
        </div>
      )}
      {values && (
        <form ref={attachForm} inert={saving} onSubmit={submit} noValidate className="max-w-7xl space-y-4">
          {hiddenInputs.map((field) => (
            <input key={field.key} type="hidden" name={field.key} value={String(values[field.key] ?? '')} />
          ))}
          {resource.header_after && <>
            <PanelsAbove {...sections} />
            {!embedded && pageTitle}
          </>}
          {values && <Slots resource={resource} place="form_before_fields" subject={id ? (saved ?? values) : values} />}
          {wizard ? (
            <Suspense fallback={<p role="status" className="text-sm text-slate-500">{t('app.loading')}</p>}>
              <FormSteps resource={resource} wizard={wizard} render={renderFields} errors={errors} busy={checking || saving} />
            </Suspense>
          ) : <Sections {...sections} errors={errors} />}
          {values && <Slots resource={resource} place="form_after_fields" subject={id ? (saved ?? values) : values} />}
          {/* With steps, records edited along with this one come on the last. */}
          <div hidden={!!wizard && !wizard.last} className="empty:hidden">
            <NestedEditors state={nested} saving={saving} onBusy={(busy) => setUploads((count) => count + (busy ? 1 : -1))} onError={onError} />
          </div>
          {!pushed && conflict}
          {refusal && (
            <p role="alert" className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700">
              {refusal}
            </p>
          )}
          <div className={`flex flex-wrap justify-end gap-2 ${embedded ? 'sticky bottom-0 bg-white py-1' : 'sticky bottom-0 border-t border-slate-200 bg-slate-50 py-3'}`}>
            {/* Where it's seen on a long form, without moving what's typed into. */}
            <div role="status" className="basis-full empty:sr-only">
              {gone ? (
                <p className="rounded-md border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900">{t('realtime.unavailable')}</p>
              ) : pushed && conflict}
            </div>
            {automatic && (
              <p role="status" className={`me-auto min-w-0 basis-full self-center text-sm wrap-anywhere sm:basis-0 sm:grow ${autosave.failed ? 'text-red-700' : 'text-slate-500'}`}>
                {live ? t('autosave.published') : <>
                  {autosave.message}
                  {manual && <span className="block text-slate-500">{t('autosave.manual')}</span>}
                </>}
              </p>
            )}
            <PageToolbar
              controls={embedded ? undefined : resource.edit_controls}
              defaults={['cancel', 'save', 'publish', 'save_another']}
              buttons={{
                cancel: embedded
                  ? <button type="button" className="btn" disabled={saving} onClick={embedded.onCancel}>{t('actions.cancel')}</button>
                  : !resource.singleton && <a href={back} className="btn">{t('actions.cancel')}</a>,
                save: canSave && (
                  <button data-hotkey="save" type="submit"
                    className={`btn-primary ${embedded || !resource.edit_controls ? 'order-last' : ''}`}
                    disabled={saving || uploads > 0 || nested.blocked || lock.heldBy !== undefined}>
                    {resource.drafts && !live ? t('drafts.save_draft') : t('actions.save')} <KeyHint action="save" />
                  </button>
                ),
                publish: canSave && resource.drafts?.can_publish && (
                  <button type="submit" value={live ? 'unpublish' : 'publish'} className="btn"
                    disabled={saving || uploads > 0 || nested.blocked || lock.heldBy !== undefined}>
                    {live ? t('drafts.unpublish') : t('drafts.publish')}
                  </button>
                ),
                save_another: canSave && !embedded && !id && !resource.singleton && (
                  <button type="submit" value="another" className="btn" disabled={saving || uploads > 0 || nested.blocked}>
                    {t('form.save_and_create_another')}
                  </button>
                ),
              }}
              action={(key) => {
                if (embedded || !id || !saved || saved._trashed) return null;
                const action = offeredActions(resource, 'show', undefined, false, saved._can?.actions).find(a => a.key === key);
                if (!action) return null;
                return (
                  <button type="button" className={action.destructive ? 'btn-danger' : 'btn'}
                    disabled={saving || actionFlow.running}
                    onClick={() => actionFlow.choose({ resource, action, ids: [saved.id], count: 1 })}>
                    <ActionLabel action={action} />
                  </button>
                );
              }}
            />
            {wizard?.previous && (
              <button type="button" className={`btn ${canSave ? '' : 'order-last'}`} disabled={checking || saving}
                onClick={() => wizard.open(wizard.previous)}>
                {t('actions.back')}
              </button>
            )}
            {wizard && !wizard.last && (
              // On a new record it's the form's button, so Enter presses it.
              <button key="next" type={wizard.free ? 'button' : 'submit'} data-hotkey={wizard.free ? undefined : 'save'}
                className={wizard.free ? 'btn' : 'btn-primary order-last'}
                disabled={checking || saving || uploads > 0}
                onClick={wizard.free ? () => next(wizard.current) : undefined}>
                {t('wizard.next')}
              </button>
            )}
          </div>
        </form>
      )}
      {!embedded && values && <HasOnePanels resource={resource} resources={resources} id={id} trail={related.trail} />}
    </>
  );
}
