import { useState } from 'react';
import { ApiError, type CustomAction } from './api';
import Dialog from './components/Dialog';
import FieldError from './components/FieldError';
import { Input } from './fields';

type Props = {
  action: CustomAction;
  running: boolean;
  onRun: (input: Record<string, unknown>) => Promise<void>;
  onCancel: () => void;
  onError: (e: unknown) => void;
};

/** A dialog asking for what an action needs before it runs. */
export default function ActionForm({ action, running, onRun, onCancel, onError }: Props) {
  const [values, setValues] = useState<Record<string, unknown>>(() =>
    Object.fromEntries(action.fields.filter((f) => f.default !== null).map((f) => [f.key, f.default])),
  );
  const [errors, setErrors] = useState<Record<string, string>>({});
  const submit = () => {
    setErrors({});
    onRun(values).catch((e) => {
      if (e instanceof ApiError && e.status === 422 && Object.keys(e.fields).length > 0) setErrors(e.fields);
      else onError(e);
    });
  };

  return (
    <Dialog title={action.label} submit={action.label} submitDisabled={running} onSubmit={submit} onCancel={onCancel}>
      {action.fields.map((f) => (
        <div key={f.key}>
          <label htmlFor={f.key} className="mb-1 block font-medium text-slate-500">
            {f.label}
            {f.required && <span className="text-red-500"> *</span>}
          </label>
          <Input
            field={f}
            value={values[f.key]}
            onChange={(v) => setValues((c) => ({ ...c, [f.key]: v }))}
            choicesUrl=""
            uploadUrl=""
            onError={onError}
          />
          {f.help && <p className="mt-1 text-slate-500">{f.help}</p>}
          <FieldError message={errors[f.key]} />
        </div>
      ))}
    </Dialog>
  );
}
