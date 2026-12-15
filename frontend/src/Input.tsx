import { lazy, Suspense, useRef, useState } from 'react';
import { ApiError, type Field, fileName, upload, type Id } from './api';
import Checkboxes from './Checkboxes';
import PasswordInput from './PasswordInput';
import { inputTime } from './clock';
import { fromInput, toInput, zone } from './datetime';
import { withParents } from './depends';
import FilesInput from './FilesInput';
import KeyValueInput from './KeyValueInput';
import { tooBig } from './uploads';
import { currencyOf, placesOf } from './money';
import MoneyInput from './MoneyInput';
import { useChoices, useMatches, useNamed } from './choices';
import FieldError from './components/FieldError';
import Custom, { componentFor } from './Custom';
import { t } from './i18n';
import Picture, { imageType } from './Picture';
import RadioGroup from './RadioGroup';
import TagsInput from './TagsInput';
import OptionSelect from './OptionSelect';
import RecordSelect from './RecordSelect';
import RepeaterInput from './RepeaterInput';
import ProgressInput from './ProgressInput';

// The editor is bigger than the rest of the panel: fetch it only when needed.
const RichEditor = lazy(() => import('./RichEditor'));
const CodeEditor = lazy(() => import('./CodeEditor'));
const MarkdownEditor = lazy(() => import('./MarkdownEditor'));

type InputProps = {
  field: Field;
  value: unknown;
  onChange: (value: unknown) => void;
  /** Where a `belongs_to` field loads its choices from. */
  choicesUrl: string;
  /** Where a `file` field sends its file. */
  uploadUrl: string;
  /** The values around it, for a field another one says something about. */
  record?: Record<string, unknown>;
  /** Where the file already saved in a `file` field can be fetched. */
  savedUrl?: string;
  /** The form's messages, for a field that has parts of its own. */
  errors?: Record<string, string>;
  /** Told when a field's parts are added, removed or moved. */
  onReshape?: () => void;
  /** Told when an upload starts and ends, so the form can wait for it. */
  onBusy?: (busy: boolean) => void;
  onError: (e: unknown) => void;
};

function FileInput({ field, value, onChange, uploadUrl, savedUrl, onBusy, onError }: InputProps) {
  const [uploading, setUploading] = useState(false);
  const [picked, setPicked] = useState<{ path: string; file: File }>();
  // Said here, by the file: the top of a long form is out of sight.
  const [refused, setRefused] = useState('');
  const path = typeof value === 'string' ? value : '';
  // A new upload isn't on the record yet, so preview the file that was picked.
  const source = picked?.path === path ? picked.file : savedUrl;

  const pick = (file: File) => {
    setRefused('');
    const big = tooBig(field, file);
    if (big) return setRefused(big);
    setUploading(true);
    onBusy?.(true);
    upload(uploadUrl, file)
      .then((path) => {
        setPicked({ path, file });
        onChange(path);
      })
      .catch((e) => {
        // Signed out is for the whole page to deal with.
        if (e instanceof ApiError && e.status === 401) onError(e);
        else setRefused((e as Error).message);
      })
      .finally(() => {
        setUploading(false);
        onBusy?.(false);
      });
  };

  return (
    <>
      <div className="relative flex flex-wrap items-center gap-3 text-sm">
        {source && imageType(path) && <Picture source={source} path={path} />}
        {path && <span className="font-medium">{fileName(path)}</span>}
        {/* The browser's own control speaks its own language and forgets the saved file. */}
        <input
          id={field.key}
          type="file"
          accept={field.accept?.join(',')}
          className="peer sr-only"
          disabled={uploading}
          onChange={(e) => {
            if (e.target.files?.[0]) pick(e.target.files[0]);
            // So the same file can be picked again after removing it.
            e.target.value = '';
          }}
        />
        <label
          htmlFor={field.key}
          className="btn peer-focus-visible:outline-2 peer-focus-visible:outline-brand-500 peer-disabled:cursor-default peer-disabled:opacity-40"
        >
          {t(path ? 'form.replace_file' : 'form.choose_file')}
        </label>
        {uploading && <span className="text-slate-400">{t('form.uploading')}</span>}
        {path && !field.required && (
          <button type="button" className="cursor-pointer text-red-600 hover:underline" onClick={() => { setRefused(''); onChange(null); }}>
            {t('form.remove_file')}
          </button>
        )}
      </div>
      <FieldError message={refused} />
    </>
  );
}

function BelongsTo({ field, value, onChange, choicesUrl, onError }: InputProps) {
  return (
    <RecordSelect
      id={field.key}
      url={choicesUrl}
      value={String(value ?? '')}
      onChange={onChange}
      none={t('form.choose')}
      className="input"
      onError={onError}
    />
  );
}

/** One checkbox per record that can be linked, with a search when there are many. */
function ManyToMany({ field, value, onChange, choicesUrl, onError }: InputProps) {
  const { first, searchable } = useChoices(choicesUrl, onError);
  const [text, setText] = useState('');
  const matches = useMatches(choicesUrl, text, onError);
  const chosen = Array.isArray(value) ? (value as Id[]) : [];
  const name = useNamed(choicesUrl, first ? chosen.map(String) : [], [...(first ?? []), ...(matches ?? [])], onError);

  if (!first) return <p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>;
  const offered = (searchable ? (matches ?? first) : first).map((c) => c.id);
  // What's ticked stays in sight, so saving never drops it unseen.
  const pinned = searchable ? chosen : chosen.filter((id) => !offered.includes(id));
  const ids = [...pinned, ...offered.filter((id) => !pinned.includes(id))];
  if (ids.length === 0 && !searchable) return <p className="py-2 text-sm text-slate-400">{t('list.empty')}</p>;
  return (
    <div className="space-y-2">
      {searchable && (
        <input
          type="search"
          className="input"
          aria-label={`${field.label}: ${t('form.type_to_search')}`}
          placeholder={t('form.type_to_search')}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
        />
      )}
      <fieldset id={field.key} className="max-h-48 space-y-1 overflow-y-auto rounded-md border border-slate-300 bg-white px-3 py-1.5 text-sm">
        {ids.map((id) => (
          <label key={id} className="flex items-center gap-2">
            <input
              type="checkbox"
              className="checkbox"
              checked={chosen.includes(id)}
              onChange={(e) => onChange(e.target.checked ? [...chosen, id] : chosen.filter((other) => other !== id))}
            />
            {name(String(id))}
          </label>
        ))}
        {matches?.length === 0 && <p className="text-slate-400">{t('form.no_matches')}</p>}
      </fieldset>
    </div>
  );
}

export function Input(given: InputProps) {
  // Choices that follow other fields are asked for with what those say.
  const props = { ...given, choicesUrl: withParents(given.choicesUrl, given.field, given.record) };
  const { field, value, onChange } = props;
  const edit = componentFor(field)?.edit;
  // Drawn once, so call whatever `onChange` is current by then.
  const latest = useRef(onChange);
  latest.current = onChange;
  const builtIn = field.dynamic && props.choicesUrl ? <Offered {...props} /> : <BuiltIn {...props} />;
  if (!edit) return builtIn;
  return (
    <Custom
      redraw={field.key}
      draw={(el) => edit(el, value, (v) => latest.current(v), { field })}
      fallback={builtIn}
    />
  );
}

/** A `select_from`, with the choices as they are now rather than at sign-in. */
function Offered(props: InputProps) {
  const { first } = useChoices(props.choicesUrl, props.onError);
  const options = first?.map((c) => ({ value: String(c.id), label: c.label, group: c.group }));
  return <BuiltIn {...props} field={options ? { ...props.field, options } : props.field} />;
}

function BuiltIn(props: InputProps) {
  const { field, value, onChange } = props;
  const common = {
    id: field.key,
    name: field.key,
    className: 'input',
    placeholder: field.placeholder ?? undefined,
  };
  const text = String(value ?? '');
  switch (field.kind) {
    case 'money': {
      const currency = currencyOf(field, props.record);
      return (
        <MoneyInput
          id={field.key}
          className="input"
          placeholder={common.placeholder}
          value={value}
          onChange={onChange}
          currency={currency}
          places={currency ? placesOf(field, currency) : 0}
        />
      );
    }
    case 'belongs_to':
      return <BelongsTo {...props} />;
    case 'many_to_many':
      return <ManyToMany {...props} />;
    case 'file':
      return <FileInput {...props} />;
    case 'files':
      return (
        <FilesInput
          field={field}
          value={Array.isArray(value) ? value.map(String) : []}
          onChange={onChange}
          uploadUrl={props.uploadUrl}
          savedUrl={props.savedUrl ? (path) => `${props.savedUrl}?${new URLSearchParams({ path })}` : undefined}
          onBusy={props.onBusy}
          onError={props.onError}
        />
      );
    case 'rich_text':
      return (
        <Suspense fallback={<p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>}>
          <RichEditor
            id={field.key}
            value={text}
            onChange={onChange}
            uploadUrl={field.pictures ? props.uploadUrl : undefined}
            onBusy={props.onBusy}
            onError={props.onError}
          />
        </Suspense>
      );
    case 'key_value':
      return <KeyValueInput id={field.key} value={value} onChange={onChange} fixed={field.fixed_keys} keyLabel={field.key_label} valueLabel={field.value_label} hints={field.row_hints} addLabel={field.add_label} removeLabel={field.remove_label} disabled={field.readonly} />;
    case 'repeater':
      return <RepeaterInput field={field} value={value} onChange={onChange} errors={props.errors} onReshape={props.onReshape} onError={props.onError} />;
    case 'markdown':
      return (
        <Suspense fallback={<p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>}>
          <MarkdownEditor id={field.key} label={field.label} value={text} onChange={onChange} rows={field.rows ?? 8} />
        </Suspense>
      );
    case 'code':
      return (
        <Suspense fallback={<p className="py-2 text-sm text-slate-400">{t('app.loading')}</p>}>
          <CodeEditor id={field.key} label={field.label} value={text} onChange={onChange} language={field.language} rows={field.rows ?? 8} />
        </Suspense>
      );
    case 'textarea':
      return <textarea {...common} rows={field.rows ?? 5} value={text} onChange={(e) => onChange(e.target.value)} />;
    case 'json':
      return (
        <textarea {...common} className="input font-mono" rows={8} spellCheck={false} value={text} onChange={(e) => onChange(e.target.value)} />
      );
    case 'date':
    case 'email':
      return <input {...common} type={field.kind} value={text} onChange={(e) => onChange(e.target.value)} />;
    case 'multi_select':
      return <Checkboxes id={field.key} label={field.label} options={field.options} value={Array.isArray(value) ? value.map(String) : []} onChange={onChange} />;
    case 'tags':
      return (
        <TagsInput
          id={field.key}
          value={Array.isArray(value) ? value.map(String) : []}
          onChange={onChange}
          suggestions={field.suggestions ?? []}
          only={field.only_suggestions}
        />
      );
    case 'datetime': {
      const local = text ? toInput(text) : '';
      return (
        <span className="flex items-center gap-2">
          <input {...common} type="datetime-local" step={local.length > 16 ? 1 : undefined} value={local} onChange={(e) => onChange(e.target.value ? fromInput(e.target.value) : '')} />
          <span className="whitespace-nowrap text-xs text-slate-500">{zone()}</span>
        </span>
      );
    }
    case 'time': {
      const clock = inputTime(text);
      // Seconds are only asked about when there are some to keep.
      return <input {...common} type="time" step={clock.length > 5 ? 1 : undefined} value={clock} onChange={(e) => onChange(e.target.value)} />;
    }
    case 'password':
      return <PasswordInput {...common} revealable={field.revealable} value={text} onChange={(e) => onChange(e.target.value)} />;
    case 'boolean':
      return (
        <input
          id={field.key}
          name={field.key}
          type="checkbox"
          role={field.toggle ? 'switch' : undefined}
          className={field.toggle ? 'switch' : 'checkbox'}
          checked={value === true}
          onChange={(e) => onChange(e.target.checked)}
        />
      );
    case 'number':
      if (field.bar) return <ProgressInput id={field.key} label={field.label} bar={field.bar} value={value} onChange={onChange} box={common} />;
      return <input {...common} inputMode="decimal" value={text} onChange={(e) => onChange(e.target.value)} />;
    case 'select':
      if (field.radio) {
        return <RadioGroup label={field.label} value={text} onChange={onChange} options={field.options} none={field.required ? undefined : t('form.no_choice')} />;
      }
      return <OptionSelect {...common} value={text} onChange={onChange} options={field.options} none={t('form.choose')} />;
    default:
      return (
        <input
          {...common}
          inputMode="text"
          value={text}
          onChange={(e) => onChange(e.target.value)}
        />
      );
  }
}
