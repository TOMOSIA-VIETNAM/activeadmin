import { useState } from 'react';
import { ApiError, type CustomAction, type Field, type ActionParent, type NoticeContent } from '../../api/api';
import Dialog from '../../components/Dialog';
import FieldError from '../../components/FieldError';
import Notice from '../../components/Notice';
import { FieldCaption, FieldHelp } from '../../fields/widgets/FieldHints';
import { focusField } from '../../fields/values/autofocus';
import { tooBig } from '../../fields/values/uploads';
import { useFocusBack } from '../../fields/widgets/useFocusBack';
import { useImageEditor } from '../../fields/widgets/useImageEditor';
import { Input } from '../../fields';
import { t } from '../../lib/i18n';
import type { ActionFiles } from './useActionFlow';

type Props = {
  action: CustomAction;
  actionUrl: string;
  continuation?: string;
  parent?: ActionParent;
  notice?: NoticeContent;
  /** Ask whether to go ahead, even if the action doesn't. */
  confirm?: boolean;
  /** How many records it will run on. */
  count: number;
  running: boolean;
  onRun: (input: Record<string, unknown>, confirmation: string, files: ActionFiles) => Promise<void>;
  onCancel: () => void;
  onError: (e: unknown) => void;
};

/** A dialog asking for what an action needs, or whether to go ahead. */
export default function ActionForm({ action, actionUrl, continuation, parent, notice, confirm, count, running, onRun, onCancel, onError }: Props) {
  const [values, setValues] = useState<Record<string, unknown>>(() =>
    Object.fromEntries(action.fields.filter((f) => f.default !== null).map((f) => [f.key, f.default])),
  );
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [files, setFiles] = useState<ActionFiles>({});
  const [typed, setTyped] = useState('');
  const params = new URLSearchParams();
  if (continuation) params.set('continuation', continuation);
  if (parent) {
    params.set('parent_resource', parent.resource);
    params.set('parent_id', String(parent.id));
    params.set('parent_key', parent.key);
  }
  const matches = !action.confirm_text || typed === action.confirm_text;
  const submit = () => {
    if (!matches || running) return;
    setErrors({});
    onRun(values, typed, files).catch((e) => {
      if (e instanceof ApiError && e.status === 422 && Object.keys(e.fields).length > 0) setErrors(e.fields);
      else {
        // With nothing filled in to lose, get out of the way of the message.
        if (action.fields.length === 0 && !continuation) onCancel();
        onError(e);
      }
    });
  };

  return (
    <Dialog
      title={action.label}
      submit={action.confirm_label ?? action.label}
      submitDisabled={running || !matches}
      danger={action.destructive}
      wide={action.wide}
      closesOnBackdrop={action.closes_on_backdrop}
      onSubmit={submit}
      onOpen={focusField}
      onCancel={onCancel}
    >
      {notice && <Notice message={notice} />}
      {action.description && <p className="whitespace-pre-line text-slate-600">{action.description}</p>}
      {(action.confirm || confirm) && (
        <p>{t(action.standalone ? 'list.confirm_standalone' : parent ? 'list.confirm_related_action' : 'list.confirm_action', { action: action.label, count })}</p>
      )}
      {action.fields.map((f) => (
        <div key={f.key} data-field-autofocus={f.autofocus || undefined}>
          <div className="mb-1 font-medium text-slate-700">
            <FieldCaption field={f} htmlFor={f.key} required={f.required} />
          </div>
          {f.kind === 'file' ? <div className="flex flex-wrap items-center gap-2">
            <ActionFile field={f} disabled={running || !!f.readonly || !!f.denied_files?.includes('upload')}
              file={files[f.key]}
              onPick={(picked, error) => {
                setErrors(current => ({ ...current, [f.key]: error ?? '' }));
                setFiles(current => {
                  const next = { ...current };
                  if (picked) next[f.key] = picked;
                  else delete next[f.key];
                  return next;
                });
              }}
            />
          </div> : <Input
            field={f}
            record={values}
            value={values[f.key]}
            onChange={(v) => setValues((c) => ({ ...c, [f.key]: v }))}
            choicesUrl={f.target ? `${actionUrl}/options/${encodeURIComponent(f.key)}${params.size ? `?${params}` : ''}` : ''}
            uploadUrl=""
            onError={onError}
          />}
          <FieldHelp field={f} />
          <FieldError message={errors[f.key]} />
        </div>
      ))}
      {action.confirm_text && (
        <div>
          <label htmlFor="_confirmation" className="mb-1 block font-medium text-slate-700">
            {t('list.type_to_confirm', { text: action.confirm_text })}
          </label>
          <input
            id="_confirmation"
            className="input"
            autoComplete="off"
            spellCheck={false}
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
          />
          <FieldError message={errors._confirmation} />
        </div>
      )}
    </Dialog>
  );
}

function ActionFile({ field, file, disabled, onPick }: {
  field: Field;
  file?: File;
  disabled: boolean;
  onPick: (file: File | undefined, error?: string) => void;
}) {
  const { prepare, editor } = useImageEditor(field);
  const [busy, setBusy] = useState(false);
  const input = useFocusBack(field.image_editor, busy);
  const pick = async (chosen: File | undefined) => {
    // So the same file can be picked again.
    if (input.current) input.current.value = '';
    setBusy(true);
    let ready: File | undefined;
    let error: string | undefined;
    try {
      ready = chosen && await prepare(chosen);
      error = ready && tooBig(field, ready);
    } catch (e) {
      error = (e as Error).message;
    }
    setBusy(false);
    // Backing out keeps the file chosen before.
    if (ready || error) onPick(error ? undefined : ready, error);
  };
  return (
    <>
      <input ref={input} id={field.key} type="file" className="peer sr-only"
        accept={field.accept?.join(',') ?? (field.aspect_ratio ? 'image/*' : undefined)}
        required={field.required && !file} disabled={disabled}
        onChange={(event) => void pick(event.currentTarget.files?.[0])}
      />
      <label htmlFor={field.key} className="btn peer-focus-visible:outline-2 peer-focus-visible:outline-brand-500 peer-disabled:opacity-40">
        {t(file ? 'form.replace_file' : 'form.choose_file')}
      </label>
      {file?.name}
      {editor}
    </>
  );
}
