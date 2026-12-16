import { useState } from 'react';
import { ApiError, type CustomAction } from '../../api/api';
import Dialog from '../../components/Dialog';
import FieldError from '../../components/FieldError';
import { FieldCaption, FieldHelp } from '../../fields/widgets/FieldHints';
import { focusField } from '../../fields/values/autofocus';
import { Input } from '../../fields';
import { t } from '../../lib/i18n';

type Props = {
  action: CustomAction;
  /** Ask whether to go ahead, even if the action doesn't. */
  confirm?: boolean;
  /** How many records it will run on. */
  count: number;
  running: boolean;
  onRun: (input: Record<string, unknown>, confirmation: string) => Promise<void>;
  onCancel: () => void;
  onError: (e: unknown) => void;
};

/** A dialog asking for what an action needs, or whether to go ahead. */
export default function ActionForm({ action, confirm, count, running, onRun, onCancel, onError }: Props) {
  const [values, setValues] = useState<Record<string, unknown>>(() =>
    Object.fromEntries(action.fields.filter((f) => f.default !== null).map((f) => [f.key, f.default])),
  );
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [typed, setTyped] = useState('');
  const matches = !action.confirm_text || typed === action.confirm_text;
  const submit = () => {
    if (!matches) return;
    setErrors({});
    onRun(values, typed).catch((e) => {
      if (e instanceof ApiError && e.status === 422 && Object.keys(e.fields).length > 0) setErrors(e.fields);
      else {
        // With nothing filled in to lose, get out of the way of the message.
        if (action.fields.length === 0) onCancel();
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
      {action.description && <p className="whitespace-pre-line text-slate-600">{action.description}</p>}
      {(action.confirm || confirm) && (
        <p>{t(action.standalone ? 'list.confirm_standalone' : 'list.confirm_action', { action: action.label, count })}</p>
      )}
      {action.fields.map((f) => (
        <div key={f.key} data-field-autofocus={f.autofocus || undefined}>
          <div className="mb-1 font-medium text-slate-700">
            <FieldCaption field={f} htmlFor={f.key} required={f.required} />
          </div>
          <Input
            field={f}
            record={values}
            value={values[f.key]}
            onChange={(v) => setValues((c) => ({ ...c, [f.key]: v }))}
            choicesUrl=""
            uploadUrl=""
            onError={onError}
          />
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
