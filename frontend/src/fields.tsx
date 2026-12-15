import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { ApiError, type Field, fileName, type Row, upload, type Id, shortId } from './api';
import Attachment from './Attachment';
import Checkboxes from './Checkboxes';
import PasswordInput from './PasswordInput';
import { inputTime, showTime } from './clock';
import { fromInput, instantOf, toInput, zone } from './datetime';
import { withParents } from './depends';
import FilesInput from './FilesInput';
import KeyValueInput from './KeyValueInput';
import { pairsText } from './keyvalue';
import { tooBig } from './uploads';
import { currencyOf, placesOf, showMoney } from './money';
import MoneyInput from './MoneyInput';
import { pill } from './tones';
import { useChoices, useMatches, useNamed } from './choices';
import FieldError from './components/FieldError';
import Custom, { componentFor } from './Custom';
import { locale, t } from './i18n';
import Picture, { imageType } from './Picture';
import RadioGroup from './RadioGroup';
import TagsInput from './TagsInput';
import OptionSelect from './OptionSelect';
import RecordSelect from './RecordSelect';
import ProgressBar from './ProgressBar';
import RepeaterInput from './RepeaterInput';
import ProgressInput from './ProgressInput';
import { href } from './route';

// The editor is bigger than the rest of the panel: fetch it only when needed.
const RichEditor = lazy(() => import('./RichEditor'));
const CodeEditor = lazy(() => import('./CodeEditor'));
const MarkdownEditor = lazy(() => import('./MarkdownEditor'));
const MarkdownView = lazy(() => import('./MarkdownView'));

/** The words of some HTML. Parsing this way runs nothing. */
export const textOf = (html: string) =>
  new DOMParser().parseFromString(html.replace(/<(br|\/div|\/p|\/li|\/h\d)>/g, '$& '), 'text/html').body.textContent ?? '';

/** The pairs of a `key_value` field on a record's page. */
function PairsTable({ value }: { value: unknown }) {
  const pairs = value && typeof value === 'object' ? Object.entries(value as Record<string, unknown>) : [];
  if (!pairs.length) return <>—</>;
  return (
    <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 text-sm">
      {pairs.map(([key, v]) => (
        <div key={key} className="contents">
          <dt className="text-slate-500">{key}</dt>
          <dd className="break-words">{String(v ?? '')}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The items of a `repeater` field on a record's page: a table, a column for each of their fields. */
function ItemsTable({ field, value, recordUrl }: { field: Field; value: unknown; recordUrl: string }) {
  const parts = field.items ?? [];
  const items = Array.isArray(value) ? (value as Row[]) : [];
  if (!items.length) return <>—</>;
  return (
    <table className="w-full text-left text-sm">
      <thead>
        <tr className="text-xs text-slate-500">
          {parts.map((p) => (
            <th key={p.key} className="pb-1 pr-3 font-medium">
              {p.label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody className="divide-y divide-slate-100">
        {items.map((it, i) => (
          <tr key={i}>
            {parts.map((p) => (
              <td key={p.key} className="py-1 pr-3 align-top">
                <Value field={p} row={it} recordUrl={recordUrl} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

type ValueProps = {
  field: Field;
  row: Row;
  recordUrl: string;
  /** Room to show more, as on the detail page. */
  large?: boolean;
};

/** A date and time as the panel writes it; seconds would only widen a column. */
export const moment = (value: string) =>
  instantOf(value).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

/** How a stored value reads in the table and on the detail page. */
export function Value({ field, row, recordUrl, large }: ValueProps) {
  const value = row[field.key];
  if (value === null || value === undefined || value === '' || (Array.isArray(value) && value.length === 0)) {
    return <span className="text-slate-400">—</span>;
  }
  const formatted = row._formatted?.[field.key];
  if (formatted !== undefined) {
    return <span className={field.kind === 'textarea' ? 'whitespace-pre-wrap' : ''}>{formatted}</span>;
  }
  const show = componentFor(field)?.show;
  if (show) {
    return <Custom redraw={row} draw={(el) => show(el, value, { field, record: row })} fallback={String(value)} />;
  }
  switch (field.kind) {
    case 'number': {
      if (field.bar) return <ProgressBar bar={field.bar} value={Number(value)} label={field.label} large={large} />;
      return <span className="tabular-nums">{Number(value).toLocaleString(locale())}</span>;
    }
    case 'money': {
      const currency = currencyOf(field, row);
      if (!currency) break;
      return <span className="tabular-nums">{showMoney(Number(value), currency, placesOf(field, currency), locale())}</span>;
    }
    case 'aggregate': {
      const figure = <span className="tabular-nums">{Number(value).toLocaleString(locale())}</span>;
      const { tally } = field;
      if (!tally?.to) return figure;
      const to =
        tally.to === 'list'
          ? `${href(tally.resource)}?${new URLSearchParams({ [`f.${tally.key}`]: String(row.id), scope: '', defaults: '0' })}`
          : // The record's own page lists what was counted.
            href(`${recordUrl.split('/').slice(-2).join('/')}`);
      return (
        <a href={to} className="text-brand-600 hover:underline">
          {figure}
        </a>
      );
    }
    case 'boolean':
      return <>{t(value ? 'values.true_label' : 'values.false_label')}</>;
    case 'datetime':
      return <>{moment(String(value))}</>;
    case 'select': {
      const at = field.options.findIndex((o) => o.value === value);
      return (
        <span className={`rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset ${pill(field, String(value))}`}>
          {field.options[at]?.label ?? String(value)}
        </span>
      );
    }
    case 'belongs_to':
      // No target: the user may not see what this points to.
      if (!field.target) return <>#{String(value)}</>;
      return (
        <a href={href(`${field.target.resource}/${value}`)} className="text-brand-600 hover:underline">
          {row._labels?.[field.key] ?? `#${value}`}
        </a>
      );
    case 'file':
      return <Attachment url={`${recordUrl}/files/${field.key}`} path={String(value)} large={large} />;
    case 'files':
      if (!Array.isArray(value)) return <>{String(value)}</>;
      return (
        <span className="flex flex-wrap items-center gap-2">
          {value.map(String).map((path) => (
            <Attachment key={path} url={`${recordUrl}/files/${field.key}?${new URLSearchParams({ path })}`} path={path} large={large} />
          ))}
        </span>
      );
    case 'many_to_many': {
      const names = row._labels?.[field.key];
      return (
        <span className="flex flex-wrap gap-1">
          {(value as Id[]).map((id, i) => {
            const chip = 'rounded-full bg-slate-100 px-2 py-0.5 text-xs';
            const name = Array.isArray(names) ? names[i] : `#${shortId(id)}`;
            return field.target ? (
              <a key={id} href={href(`${field.target.resource}/${id}`)} className={`${chip} text-brand-600 hover:underline`}>
                {name}
              </a>
            ) : (
              <span key={id} className={chip}>{name}</span>
            );
          })}
        </span>
      );
    }
    case 'rich_text':
      // The server has already cleaned it.
      return large ? (
        <div className="rich-text" dangerouslySetInnerHTML={{ __html: String(value) }} />
      ) : (
        <>{textOf(String(value))}</>
      );
    case 'textarea':
      return <span className="whitespace-pre-wrap">{String(value)}</span>;
    case 'markdown':
      return large ? (
        <Suspense fallback={<span className="text-slate-400">{t('app.loading')}</span>}>
          <MarkdownView text={String(value)} />
        </Suspense>
      ) : (
        <>{String(value)}</>
      );
    case 'key_value':
      return large ? <PairsTable value={value} /> : <>{pairsText(value)}</>;
    case 'repeater':
      return large ? <ItemsTable field={field} value={value} recordUrl={recordUrl} /> : <>{t('values.item_count', { count: Array.isArray(value) ? value.length : 0 })}</>;
    case 'code':
      return large ? (
        <pre className="overflow-x-auto rounded-md bg-slate-50 p-3 font-mono text-xs">{String(value)}</pre>
      ) : (
        <code className="font-mono text-xs">{String(value)}</code>
      );
    case 'date':
      // Without a time, `new Date` would read it as UTC and may show the day before.
      return <>{new Date(`${value}T00:00:00`).toLocaleDateString(locale())}</>;
    case 'tags':
      if (!Array.isArray(value)) return <>{String(value)}</>;
      return (
        <span className={`inline-flex flex-wrap gap-1 ${value.length > 1 ? 'min-w-40' : ''}`}>
          {value.map((tag) => (
            <span key={String(tag)} className="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">
              {String(tag)}
            </span>
          ))}
        </span>
      );
    case 'time':
      return <span className="tabular-nums">{showTime(String(value), locale())}</span>;
    case 'email':
      return <a href={`mailto:${value}`} className="text-brand-600 hover:underline">{String(value)}</a>;
    case 'text':
      if (!field.protocol) return <>{String(value)}</>;
      return <a href={`${field.protocol}:${value}`} className="text-brand-600 hover:underline">{String(value)}</a>;
    case 'multi_select':
      if (!Array.isArray(value)) return <>{String(value)}</>;
      return (
        <span className={`inline-flex flex-wrap gap-1 ${value.length > 1 ? 'min-w-40' : ''}`}>
          {value.map(String).map((chosen) => (
            <span key={chosen} className={`rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset ${pill(field, chosen)}`}>
              {field.options.find((o) => o.value === chosen)?.label ?? chosen}
            </span>
          ))}
        </span>
      );
    case 'json':
      return <pre className="overflow-x-auto text-xs">{JSON.stringify(value, null, 2)}</pre>;
    default:
      return <>{String(value)}</>;
  }
}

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
