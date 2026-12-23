import KeyHint from '../../components/KeyHint';
import Callouts from '../../components/Callouts';
import PageTitle from '../../components/PageTitle';
import ResourceAccent from '../../components/ResourceAccent';
import PageToolbar from '../../components/PageToolbar';
import Notice from '../../components/Notice';
import { ActionLabel, offeredActions } from '../actions/Actions';
import useActionFlow from '../actions/useActionFlow';
import Dialog from '../../components/Dialog';
import DiscreetInformation from './DiscreetInformation';
import { NestedEditors, useNestedForms } from './NestedEditor';
import { clearDependents } from '../../fields/values/depends';
import { addTags } from '../../fields/values/tags';
import Crumbs from '../../components/Crumbs';
import { useRecordLock } from './useRecordLock';
import { absorbed, movedOn, outdated, pending, same } from './autosave';
import { useRealtime } from '../realtime/useRealtime';
import { useAutosave } from './useAutosave';
import { type FormEvent, lazy, Suspense, useCallback, useEffect, useId, useRef, useState } from 'react';
import { type ActionParent, ApiError, endpoint, type Choice, type Field, type NoticeContent, request, type Resource, type Row, titleOf } from '../../api/api';
import AffixButton from './AffixButton';
import FieldError from '../../components/FieldError';
import DerivedInput from '../../fields/widgets/DerivedInput';
import { FieldCaption, FieldHelp, NullValueHelp } from '../../fields/widgets/FieldHints';
import { focusField } from '../../fields/values/autofocus';
import useConfirm from '../../components/useConfirm';
import { componentFor } from '../../fields/Custom';
import ErrorPage, { LoadFailed } from '../../pages/ErrorPage';
import { Input, Value } from '../../fields';
import { recordMessage, t } from '../../lib/i18n';
import { recordFailure } from './recordFailure';
import { listPage } from '../list/listUrl';
import { withoutDirectUploads, withoutItemErrors } from '../../fields/values/repeater';
import FieldGrid from './FieldGrid';
import HasOnePanels from './HasOnePanels';
import { rowClass } from './layout';
import Sections, { PanelsAbove } from './Sections';
import { follow, go, guard, href } from '../../app/route';
import type { RecordParent } from '../../app/place';
import { formTrail, nestedRecord, withTrail } from './relatedTrail';
import { useRelatedBreadcrumbs } from './useRelatedBreadcrumbs';
import { blankRequired, errorsAfter, type Step } from './steps';
import { useWizard } from './useWizard';
import Slots from '../slots/Slots';
import { segment, splitIds } from '../../lib/ids.ts';

const FormSteps = lazy(() => import('./FormSteps'));

type Props = {
  resource: Resource;
  resources: Resource[];
  query: string;
  id?: string;
  parentRecord?: RecordParent;
  /**
   * For a new record: the id and resource of the page it was started from, or
   * the record to `copy`.
   */
  start?: URLSearchParams;
  onError: (e: unknown) => void;
  embedded?: {
    parent?: ActionParent;
    onSave: (row: Row) => void | Promise<void>;
    onCancel: () => void;
    onSaving?: (saving: boolean) => void;
    /** Kept saying whether something was typed. */
    unsaved?: { current: () => boolean };
  };
};

type QuickCreate = {
  resource: Resource;
  field: string;
  choicesUrl: string;
  select: (id: string) => void;
};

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

const jsonText = (value: unknown) => (value === null ? '' : JSON.stringify(value, null, 2));

/** A loaded record as the form edits it: JSON as text. */
const editable = (fields: Field[], row: Row): Record<string, unknown> => ({
  ...row,
  ...Object.fromEntries(fields.filter((f) => f.kind === 'json').map((f) => [f.key, jsonText(row[f.key])])),
});

/** What a new record's form starts with. */
const defaults = (fields: Field[]) =>
  Object.fromEntries(
    fields
      .filter((f) => f.default !== null)
      .map((f) => [f.key, f.kind === 'json' ? jsonText(f.default) : f.default]),
  );

/** `text` from the address as the form holds it, or nothing if it can't be. */
function fromAddress(field: Field, text: string): unknown {
  switch (field.kind) {
    case 'boolean':
    case 'stamp':
      return text === 'true' ? true : text === 'false' ? false : undefined;
    case 'money':
      return /^-?\d+$/.test(text) ? text : undefined;
    case 'number':
      return text.trim() && Number.isFinite(Number(text)) ? text : undefined;
    case 'select':
    case 'status':
      return field.options.some((o) => o.value === text) ? text : undefined;
    case 'multi_select': {
      const chosen = text.split(',');
      const known = field.options.map((o) => o.value);
      return chosen.every((value) => known.includes(value)) ? chosen : undefined;
    }
    case 'tags':
      return addTags([], text, field.only_suggestions ? field.suggestions : undefined);
    case 'many_to_many':
      // Ids as the server sends them, so the boxes tick.
      return splitIds(text);
    default:
      return text;
  }
}

/** What a link asks a new record to start with, as far as it's allowed to. */
const prefilled = (fields: Field[], allowed: string[], start?: URLSearchParams) =>
  Object.fromEntries(
    fields
      .filter((f) => allowed.includes(f.key))
      .flatMap((f) => {
        const text = start?.get(`v.${f.key}`);
        const value = text == null ? undefined : fromAddress(f, text);
        return value === undefined ? [] : [[f.key, value]];
      }),
  );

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

const readOnlyPreview = (field: Field) => field.kind === 'record_link' || (field.kind === 'array' && field.readonly);

const differs = (from: Record<string, unknown>, to: Record<string, unknown>) =>
  Object.keys({ ...from, ...to }).some((key) => same(from[key]) !== same(to[key]));

export default function Form({ resource, resources, query, id, start, onError, embedded, parentRecord }: Props) {
  const formId = useId();
  const controlId = (key: string) => embedded ? `${formId}-${key}` : key;
  // A value of another record can only be changed on a record that exists.
  const fields = resource.fields.filter((f) => !f.readonly && f.on_form && !(f.through && !id));
  const base = href(resource.name);
  // The relations filled in when creating from another record.
  const owner = embedded?.parent;
  const given = fields.filter((f) => f.kind === 'belongs_to' && (owner ? f.key === owner.key : start?.has(f.key)));
  const givenValues = given.map((f) => [f.key, owner ? String(owner.id) : start!.get(f.key)!]);
  const from = owner?.resource ?? start?.get('from');
  const reference = from && givenValues[0] ? `${from}/${givenValues[0][1]}` : undefined;
  const parent = reference ? href(reference) : undefined;
  // The record a new one is being filled in from.
  const copy = (!id && resource.duplicate && start?.get('copy')) || undefined;
  const source = copy ?? id;
  const expected = reference ? `${reference}/${given[0].key}` : undefined;
  const context = id && parentRecord ? nestedRecord(resource, id, parentRecord) : undefined;
  const recordUrl = context?.url ?? endpoint(resource, source);
  const related = useRelatedBreadcrumbs(resource.name, source, context?.query ?? (embedded || source ? query : formTrail(query, expected)), resources);
  const back = context?.path ?? (source ? withTrail(`${base}/${source}`, related.trail) : (related.parent ?? parent ?? listPage(resource.name)));
  const [actionNotice, setActionNotice] = useState<NoticeContent>('');
  const actionFlow = useActionFlow(onError, setActionNotice);
  const [values, setValues] = useState<Record<string, unknown> | undefined>(
    source
      ? undefined
      : {
          ...defaults(fields),
          ...prefilled(fields, resource.prefill, start),
          ...Object.fromEntries(givenValues),
        },
  );
  const [errors, setErrors] = useState<Record<string, string>>({});
  // Why a save was refused, when it isn't about one field.
  const [refusal, setRefusal] = useState('');
  const [saving, setSaving] = useState(false);
  // The field whose button is waiting on the app.
  const [pressing, setPressing] = useState<string>();
  const [quickCreate, setQuickCreate] = useState<QuickCreate>();
  const formElement = useRef<HTMLFormElement>(null);
  const attachForm = useCallback((node: HTMLFormElement | null) => {
    formElement.current = node;
    focusField(node);
  }, []);
  const { dialog, ask } = useConfirm();
  const [uploads, setUploads] = useState(0);
  const nested = useNestedForms(resource, resources, id, onError);
  // Files as they were loaded: sending one back unchanged isn't needed.
  const [saved, setSaved] = useState<Row>();
  // The heading keeps the saved title while the user edits.
  const [title, setTitle] = useState<string>();
  // The record as someone else saved it while this form was open.
  const [theirs, setTheirs] = useState<Row>();
  // Said by the server while typing, rather than found out on saving.
  const [pushed, setPushed] = useState(false);
  // Deleted, or taken out of the user's reach, while this form was open.
  const [gone, setGone] = useState(false);
  const sending = useRef(false);
  // When the record in the form was asked for.
  const asOf = useRef(0);
  // Editing, not copying: the record says what doesn't apply or is locked.
  const hidden = (id && saved?._hidden) || [];
  const locked = [...((id && saved?._locked) || []), ...(parentRecord ? [parentRecord.key] : [])];
  /** Ask the app for the value a field's button fills in. Nothing is saved. */
  const press = (field: Field) => {
    if (!values || pressing) return;
    setPressing(field.key);
    setErrors((e) => Object.fromEntries(Object.entries(e).filter(([key]) => key !== field.key)));
    request<{ value: unknown }>(`${endpoint(resource)}/fields/${encodeURIComponent(field.key)}/action`, 'POST', {
      record: id,
      values,
    })
      .then(({ value }) => {
        wizard?.changed(field.key);
        setValues((c) => (c ? { ...c, [field.key]: value } : c));
      })
      .catch((e: unknown) => {
        if (e instanceof ApiError && e.status === 422) setErrors((c) => ({ ...c, ...e.fields }));
        else onError(e);
      })
      .finally(() => setPressing(undefined));
  };
  const shown = resource.fields.filter((f) =>
    f.kind !== 'hidden' && (fields.includes(f) || (f.on_form && (f.kind === 'heading' || (readOnlyPreview(f) && !!id)))) && !hidden.includes(f.key),
  );
  const hiddenInputs = fields.filter((f) =>
    f.kind === 'hidden' && !hidden.includes(f.key) && !locked.includes(f.key),
  );

  const wizard = useWizard({
    resource,
    fields: shown,
    status: id ? saved?._sections : undefined,
    ready: !!values,
    free: !!id,
    linked: !embedded,
  });
  // The field to take the user to; a new object each time, for the same one again.
  const [toFocus, setToFocus] = useState<{ key: string }>();
  // A step of the form is being checked.
  const [checking, setChecking] = useState(false);
  // A new record is saved from its last step.
  const canSave = !wizard || wizard.free || wizard.last;
  // The form as it was opened, to tell whether leaving would lose anything.
  const opened = useRef(values);
  const done = useRef(false);
  const lock = useRecordLock(resource, id);
  // Whether the record being edited is published, for a resource with drafts.
  const live = !!id && !!saved?._published;
  const unsaved = useRef<() => boolean>(() => false);
  unsaved.current = () => !done.current && (nested.payload.length > 0
    || (!!opened.current && !!values && differs(opened.current, values)));
  if (embedded?.unsaved) embedded.unsaved.current = unsaved.current;
  // Kept up with a save that lands between renders.
  const current = useRef(values);
  current.current = values;
  const guardNavigation = !embedded || !!id;
  useEffect(() => guardNavigation ? guard(() => unsaved.current()) : undefined, [guardNavigation]);

  const show = (row: Row) => {
    setSaved(row);
    if (row._title) setTitle(titleOf(resource, id!, row));
    opened.current = editable(fields, row);
    setValues(opened.current);
  };

  /** Start a new record with what may be copied from `row`. */
  const fill = (row: Row) => {
    setSaved(row);
    setTitle(titleOf(resource, copy!, row));
    const loaded = editable(fields, row);
    const copied = fields.filter((f) => !f.direct_upload && resource.duplicate!.includes(f.key));
    const value = (f: Field) => (f.items ? withoutDirectUploads(f, loaded[f.key]) : loaded[f.key]);
    opened.current = { ...defaults(fields), ...Object.fromEntries(copied.map((f) => [f.key, value(f)])) };
    setValues(opened.current);
  };

  // Why there's no record to start from.
  const [failed, setFailed] = useState<Error>();
  const load = () => {
    if (!source) return;
    setFailed(undefined);
    asOf.current = performance.now();
    request<Row>(recordUrl)
      .then(copy ? fill : show)
      .catch((e: Error) => (e instanceof ApiError && e.status === 401 ? onError(e) : setFailed(e)));
  };
  useEffect(load, []);

  const savedPage = (record: Row) => {
    const destination = id ? resource.after_update : resource.after_create;
    const show = context?.path ?? `${base}/${segment(record.id)}`;
    // There's no list, and one record to come back to.
    if (resource.singleton) return base;
    if (destination === 'index') return listPage(resource.name);
    if (destination === 'edit') return `${show}/edit`;
    if (destination && typeof destination === 'object') return destination.path;
    if (context) return show;
    if (destination === 'show') return withTrail(show, related.trail);
    return parent ? (related.parent ?? parent) : withTrail(show, related.trail);
  };

  const nextForm = () => {
    const query = parent && new URLSearchParams([
      ...givenValues,
      ['from', from!],
    ]);
    return `${base}/new${query ? `?${query}` : ''}`;
  };

  /** What's in the form, as the server takes it. */
  const written = () => {
    const values = current.current;
    const unchanged = (f: Field) =>
      (f.kind === 'file' || f.kind === 'files' || f.kind === 'location' || f.kind === 'belongs_to_any') &&
      saved && values?.[f.key] === saved[f.key];
    const body = { ...values };
    delete body._discreet;
    delete body._sections;
    for (const field of resource.fields) {
      if (readOnlyPreview(field)) delete body[field.key];
    }
    for (const f of fields.filter((f) => unchanged(f) || f.derivation || locked.includes(f.key))) delete body[f.key];
    return body;
  };

  /** Take the user to the first of the `refused` fields. */
  const focusRefused = (refused: Record<string, string>) => {
    wizard?.showErrors(refused);
    const first = shown.find((f) => refused[f.key]);
    if (first) setToFocus({ key: first.key });
  };
  // Once the step is drawn, and then its tab: what's hidden takes no focus.
  useEffect(() => {
    if (!toFocus || saving) return;
    const soon = setTimeout(() => {
      const input = formElement.current?.querySelector<HTMLElement>(`#${CSS.escape(controlId(toFocus.key))}`);
      input?.scrollIntoView({ block: 'center' });
      input?.focus({ preventScroll: true });
    });
    return () => clearTimeout(soon);
  }, [toFocus, saving]);
  // The form takes no input while it's saved. What had the keyboard gets it back.
  const typing = useRef<HTMLElement>(null);
  useEffect(() => {
    if (saving || !typing.current) return;
    if (document.activeElement === document.body) typing.current.focus();
    typing.current = null;
  }, [saving]);

  /** Show why the server said no, under the fields or below the form. */
  const showRefused = (error: ApiError, errors: Record<string, string>, failure: 'create_failed' | 'update_failed') => {
    // What isn't about an input on this form is said below it.
    const unseen = Object.entries(errors).filter(([key]) => !shown.some((f) => f.key === key));
    const detail = Object.keys(error.fields).length ? unseen.map(([, message]) => message).join(', ') : error.message;
    setRefusal([recordMessage(resource.name, failure), detail].filter(Boolean).join(' '));
  };

  /** Fetch a record that changed meanwhile, to say what's different. */
  const fetchTheirs = () =>
    request<Row>(recordUrl)
      .then((row) => {
        setPushed(false);
        setTheirs(row);
      })
      .catch((error) => onError(recordFailure(resource.name, 'update_failed', error)));

  // Only the Edit page saves by itself, and never what is live already.
  const automatic = id && !embedded ? resource.autosave : undefined;
  const automaticKeys = fields.map((f) => f.key).filter((key) => automatic?.fields.includes(key));
  const saveable = !!automatic && !done.current && !!values && !!saved && !saved._trashed && !live
    && (saved._can ?? resource.can).update;
  const changes = saveable ? pending(written(), opened.current!, automaticKeys) : {};
  // Changed, but only Save takes it: a password, say.
  const manual = saveable && fields.some((f) =>
    !automaticKeys.includes(f.key) && same(values![f.key]) !== same(opened.current![f.key]));

  // What was refused and has since been put right says nothing any more.
  const waiting = Object.keys(changes);
  const waited = useRef(waiting);
  useEffect(() => {
    const before = waited.current;
    waited.current = waiting;
    setErrors((old) => outdated(old, before, waiting));
  }, [waiting.join()]);

  const absorb = (sent: Record<string, unknown>, row: Row) => {
    const fresh = editable(fields, row);
    const keys = fields.map((f) => f.key);
    const before = opened.current!;
    const merge = (now: Record<string, unknown>) => absorbed(now, before, sent, fresh, keys, row._locked);
    const next = merge(current.current!);
    opened.current = next.baseline;
    current.current = next.values;
    setValues((now) => now && merge(now).values);
    // A write answers without what only the record's page asks for.
    setSaved((old) => ({ ...old!, _hidden: undefined, _locked: undefined, ...row }));
    if (row._title) setTitle(titleOf(resource, id!, row));
    setErrors((old) => outdated(old, Object.keys(sent), []));
    setRefusal('');
  };

  const autosave = useAutosave({
    url: id ? recordUrl : '',
    after: saveable ? automatic.after : undefined,
    changes,
    held: saving || checking || uploads > 0 || !!pressing || !!quickCreate || actionFlow.running
      || !!theirs || lock.heldBy !== undefined,
    version: () => current.current?._version,
    onSaved: absorb,
    onRefused: (error) => setErrors(error.fields),
    onConflict: fetchTheirs,
    onExpired: onError,
  });

  /** Someone else changed the record: see whether this form is behind. */
  const lookAgain = async (): Promise<void> => {
    // An autosave under way moves the record's version on.
    await autosave.settle();
    if (done.current || sending.current) return;
    const from = opened.current;
    let fresh: Row;
    try {
      fresh = await request<Row>(recordUrl);
    } catch (error) {
      // Anything else passes; saving will say if it matters.
      if (error instanceof ApiError && (error.status === 403 || error.status === 404)) setGone(true);
      return;
    }
    // The form saved itself meanwhile, so what came back may be older.
    await autosave.settle();
    if (opened.current !== from) return lookAgain();
    if (done.current || sending.current || !opened.current) return;
    setGone(false);
    if (!movedOn(editable(fields, fresh), current.current!, opened.current, fields.map((f) => f.key))) return;
    setPushed(true);
    setTheirs(fresh);
  };
  useRealtime(resource.name, id && saved ? [saved.id] : undefined, (told) => {
    if (told === 'stale' || told.includes(String(saved!.id))) void lookAgain();
  }, asOf);

  /** Have the server check the open step, and go on if it passes. */
  const next = (step: Step) => {
    if (!values || checking || saving || uploads > 0) return;
    const failure = id ? 'update_failed' : 'create_failed';
    const later = (current: Record<string, string>) => errorsAfter(wizard!.steps, step, current);
    setRefusal('');
    setTheirs(undefined);
    const blank = blankRequired(step.fields, values, locked, !!id);
    if (blank.length) {
      const found = Object.fromEntries(blank.map((f) => [f.key, t('errors.required', { field: f.label })]));
      setErrors((current) => ({ ...later(current), ...found }));
      focusRefused(found);
      return;
    }
    setErrors(later);
    setChecking(true);
    const record = id ? `?record=${encodeURIComponent(id)}` : '';
    autosave.settle()
      .then(() => request(`${endpoint(resource)}/steps/${step.index}${record}`, 'POST', written()))
      .then(() => {
        if (wizard!.isOn(step)) wizard!.pass(step);
      })
      .catch((e) => {
        if (!wizard!.isOn(step)) return;
        if (id && e instanceof ApiError && e.status === 409) return fetchTheirs();
        if (!(e instanceof ApiError && e.status === 422)) return onError(recordFailure(resource.name, failure, e));
        setErrors((current) => ({ ...later(current), ...e.fields }));
        focusRefused(e.fields);
        // What's wrong with the step's own fields is said under them.
        if (!step.fields.some((f) => e.fields[f.key])) showRefused(e, e.fields, failure);
      })
      .finally(() => setChecking(false));
  };

  /** Save what's in the form over `version` of the record. */
  const save = async (version?: unknown, another = false, publish?: boolean) => {
    typing.current = document.activeElement as HTMLElement | null;
    setToFocus(undefined);
    setSaving(true);
    sending.current = true;
    embedded?.onSaving?.(true);
    setErrors({});
    nested.showErrors({});
    setRefusal('');
    setTheirs(undefined);
    // An autosave under way moves the record's version on.
    await autosave.settle();
    const body: Record<string, unknown> = written();
    if (nested.payload.length) body._nested = nested.payload;
    if (publish !== undefined) body._publish = publish;
    if (version !== undefined) body._version = version;
    request<Row>(id ? recordUrl : endpoint(resource), id ? 'PUT' : 'POST', body)
      .then((row) => {
        done.current = true;
        if (embedded) {
          return embedded.onSave(row);
        } else if (another) {
          go(nextForm(), t('form.created_continue'), { revisit: true });
        } else {
          follow(savedPage(row), recordMessage(resource.name, id ? 'updated' : 'created'), { revisit: true });
        }
      })
      .catch((e) => {
        // Changed meanwhile.
        if (id && e instanceof ApiError && e.status === 409) return fetchTheirs();
        const failure = id ? 'update_failed' : 'create_failed';
        if (!(e instanceof ApiError && e.status === 422)) {
          return onError(recordFailure(resource.name, failure, e));
        }
        const parentErrors = nested.showErrors(e.fields);
        setErrors(parentErrors);
        focusRefused(e.fields);
        showRefused(e, parentErrors, failure);
      })
      .finally(() => {
        sending.current = false;
        setSaving(false);
        embedded?.onSaving?.(false);
      });
  };

  const confirmSave = (version?: unknown, another = false, publish?: boolean) => {
    if (!values || saving || uploads > 0 || nested.blocked) return;
    if (!resource.confirm_on_save) return save(version, another, publish);
    const overwrite = version !== undefined;
    ask({
      label: t('form.confirm_save'),
      submit: t(overwrite ? 'conflict.overwrite' : 'actions.save'),
      text: t(overwrite ? 'form.confirm_overwrite' : id ? 'form.confirm_update' : 'form.confirm_create'),
      onYes: () => save(version, another, publish),
    });
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    // Enter on a step before the last means Next.
    if (!canSave) return next(wizard!.current);
    const asked = (event.nativeEvent as SubmitEvent).submitter?.getAttribute('value');
    const another = !id && asked === 'another';
    confirmSave(undefined, another, asked === 'publish' ? true : asked === 'unpublish' ? false : undefined);
  };

  /** The fields they changed since this form loaded the record. */
  const changed =
    theirs && saved ? shown.filter((f) => JSON.stringify(theirs[f.key]) !== JSON.stringify(saved[f.key])) : [];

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
              <div className={sizeOf(f)}>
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
