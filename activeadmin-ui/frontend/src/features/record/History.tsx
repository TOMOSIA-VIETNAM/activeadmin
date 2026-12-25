import { dayText } from '../../lib/datetime';
import { arrayWords } from '../../fields/values/array';
import { areaWords } from '../../fields/values/area';
import { enabledKeys } from '../../fields/values/booleanGroup';
import { starsText } from '../../fields/widgets/Stars';
import { currencyOf, placesOf, showMoney } from '../../fields/values/money';
import { useEffect, useState } from 'react';
import { type Choice, endpoint, type Field, fileName, type Id, request, type Resource, shortId } from '../../api/api';
import { AT_ONCE, nameOf } from '../../fields/values/choices';
import { pairsText } from '../../fields/values/keyvalue';
import { itemsText, valuesUnder } from '../../fields/values/repeater';
import { rangeText } from '../../fields/values/slider';
import { translationsOf } from '../../fields/values/translations';
import { moment } from '../../fields';
import { t, locale } from '../../lib/i18n';
import useConfirm from '../../components/useConfirm';
import { CommentForm, CommentLine, useRecordComments } from './Comments';
import { joinIds } from '../../lib/ids.ts';

export type Entry = {
  id: Id;
  action: 'create' | 'update' | 'delete' | 'restore' | 'force_delete' | 'action' | 'publish' | 'unpublish' | 'take_over' | 'restore_version' | 'revert' | 'impersonate' | 'stop_impersonate';
  /** The action's name, for `action`. */
  label: string | null;
  user: string;
  at: string;
  /** By field: before and after, or `null` when the values are secret. */
  changes: Record<string, [unknown, unknown] | null>;
  /** An edit this user may take back, as far as can be told before trying. */
  revertible?: boolean;
};

/** Takes back one edit, after asking. */
export function Undo({ resource, id, event, onDone, onError }: { resource: Resource; id: Id; event: Id; onDone: () => void; onError: (e: unknown) => void }) {
  const { dialog, ask } = useConfirm();
  const [busy, setBusy] = useState(false);
  const undo = () =>
    ask({
      label: t('history.undo'),
      text: t('history.undo_confirm'),
      onYes: () => {
        setBusy(true);
        request(`${endpoint(resource, String(id))}/history/${event}/revert`, 'POST')
          .then(onDone)
          .catch(onError)
          .finally(() => setBusy(false));
      },
    });
  return (
    <>
      {dialog}
      <button type="button" className="btn mt-1.5 px-2 py-1 text-xs" disabled={busy} onClick={undo}>
        {t('history.undo')}
      </button>
    </>
  );
}

/** What a record a field points to is called. */
export type Named = (field: Field, id: Id) => string;

/**
 * The names of every record the history mentions. One that's gone, or out of
 * the user's reach, stays `#id`.
 */
export function useNames(resource: Resource, entries: Entry[] | undefined): Named {
  const [names, setNames] = useState(new Map<string, string>());

  useEffect(() => {
    // No target: not a link, or one the user may not follow.
    // A field of a list's items is named by the keys that lead to it.
    const links = (fields: Field[], above: string[]): [Field, string[]][] =>
      fields.flatMap((f) => [...(f.target ? [[f, [...above, f.key]] as [Field, string[]]] : []), ...links(f.items ?? [], [...above, f.key])]);
    for (const [field, [column, ...rest]] of links(resource.fields, [])) {
      const address = [column, ...rest].join('.');
      const changed = (entries ?? []).flatMap((e) => [e.changes[column] ?? []].flat(1));
      const list = resource.fields.find((f) => f.key === column)!;
      const ids = [...new Set(rest.length ? changed.flatMap((side) => valuesUnder(list, side, rest)) : changed.flat(1))]
        .filter((id) => typeof id === 'number' || typeof id === 'string');
      for (let at = 0; at < ids.length; at += AT_ONCE) {
        const wanted = new URLSearchParams({ ids: joinIds(ids.slice(at, at + AT_ONCE)) });
        request<Choice[]>(`${endpoint(resource)}/options/${address}?${wanted}`)
          .then((found) =>
            setNames((known) => new Map([...known, ...found.map((c) => [`${address}:${c.id}`, nameOf(c)] as const)])),
          )
          // The ids still say what changed.
          .catch(() => {});
      }
    }
  }, [entries]);

  return (field, id) => names.get(`${field.key}:${id}`) ?? `#${shortId(id)}`;
}

export function words(field: Field, value: unknown, named: Named, record: Record<string, unknown>): string {
  if (value === null || value === undefined || value === '') return '—';
  if (field.kind === 'array') return arrayWords(field, value) || '—';
  if (field.kind === 'area') return areaWords(value) || '—';
  if (field.kind === 'stars') return starsText(field, value);
  if (field.kind === 'range') return rangeText(value) || '—';
  if (field.translations?.length && typeof value === 'object' && !Array.isArray(value)) {
    const texts = Object.entries(translationsOf(value)).filter(([, text]) => text !== '');
    return texts.length ? texts.map(([language, text]) => `${language.toUpperCase()}: ${text}`).join(' · ') : '—';
  }
  const currency = field.kind === 'money' ? currencyOf(field, record) : undefined;
  if (currency) return showMoney(value as number | string, currency, placesOf(field, currency), locale());
  if (field.kind === 'files' && Array.isArray(value)) return value.length ? value.map((path) => fileName(String(path))).join(', ') : '—';
  if (field.kind === 'multi_select' || field.kind === 'checkbox_list' || field.kind === 'boolean_group') {
    const keys = field.kind === 'boolean_group' ? enabledKeys(field, value) : Array.isArray(value) ? value : [];
    return keys.length ? keys.map((key) => field.options.find((o) => o.value === key)?.label ?? String(key)).join(', ') : '—';
  }
  // Tags are words already; other lists are ids.
  if (field.kind === 'tags' && Array.isArray(value)) return value.length ? value.join(', ') : '—';
  if (field.kind === 'repeater' || field.kind === 'blocks') {
    const part = (p: Field, v: unknown, item: Record<string, unknown>, type?: string) =>
      words({ ...p, key: [field.key, type, p.key].filter(Boolean).join('.') }, v, named, item);
    return itemsText(field, value, part, (type) => t('values.unavailable_block', { type })) || '—';
  }
  if (Array.isArray(value)) return value.length ? value.map((id: Id) => named(field, id)).join(', ') : '—';
  switch (field.kind) {
    case 'datetime':
    case 'stamp':
      return moment(String(value));
    case 'date':
      return dayText(String(value), locale(), field.date_format);
    case 'boolean':
      return t(value ? 'values.true_label' : 'values.false_label');
    case 'select':
    case 'status':
    case 'country':
      return field.select_display_value ? String(value) : field.options.find((o) => o.value === value)?.label ?? String(value);
    case 'belongs_to':
      return named(field, value as Id);
    case 'file':
      return fileName(String(value));
    case 'key_value':
      return pairsText(value) || '—';
    default:
      return typeof value === 'object' ? JSON.stringify(value) : String(value);
  }
}

/** What the entry says each field was before (0) or after (1) it. */
export const side = (entry: Pick<Entry, 'changes'>, at: 0 | 1) =>
  Object.fromEntries(
    Object.entries(entry.changes)
      .filter(([, change]) => Array.isArray(change))
      .map(([key, change]) => [key, (change as unknown[])[at]]),
  );

/** Each field an entry changed, from what it was to what it became. */
export function ChangeLines({ resource, record, entry, named }: { resource: Resource; record: Record<string, unknown>; entry: Pick<Entry, 'changes'>; named: Named }) {
  return (
    <>
      {resource.fields
        .filter((f) => f.key in entry.changes)
        .map((f) => {
          const change = entry.changes[f.key];
          return (
            <div key={f.key} className="mt-0.5 break-words text-slate-500">
              {f.label}:{' '}
              {change ? (
                <>
                  <span className="line-through">{words(f, change[0], named, { ...record, ...side(entry, 0) })}</span> →{' '}
                  <span className="text-slate-800">{words(f, change[1], named, { ...record, ...side(entry, 1) })}</span>
                </>
              ) : (
                t('history.changed')
              )}
            </div>
          );
        })}
    </>
  );
}

type Props = {
  resource: Resource;
  /** The record as it is now, for what an entry didn't change. */
  record: Record<string, unknown>;
  id: string;
  showComments: boolean;
  /** Changes when the record does, to load the history again. */
  version: unknown;
  /** Called after an edit was taken back: the record is different now. */
  onReverted: () => void;
  onError: (e: unknown) => void;
};

/** What has happened to a record, newest first. */
export default function History({ resource, record, id, version, showComments, onReverted, onError }: Props) {
  const [entries, setEntries] = useState<Entry[]>();
  const named = useNames(resource, entries);
  const base = endpoint(resource, id);
  const comments = useRecordComments(showComments ? `${base}/comments` : undefined, onError);

  useEffect(() => {
    if (!resource.history) return;
    const controller = new AbortController();
    request<Entry[]>(`${base}/history`, 'GET', undefined, { signal: controller.signal })
      .then((rows) => { if (!controller.signal.aborted) setEntries(rows); })
      .catch((error) => { if (!controller.signal.aborted) onError(error); });
    return () => controller.abort();
  }, [base, resource.history, version]);

  if (!showComments && !entries) return null;
  const timeline = [
    ...(entries ?? []).map((value) => ({ kind: 'history' as const, value })),
    ...(comments.data?.comments ?? []).map((value) => ({ kind: 'comment' as const, value })),
  ];
  if (showComments) timeline.sort((a, b) => Date.parse(b.value.at) - Date.parse(a.value.at));
  const ready = (!resource.history || !!entries) && (!showComments || !!comments.data);
  return (
    <section className="mt-5">
      <h2 className="mb-1.5 text-base font-semibold">{t(showComments ? 'comments.title' : 'history.title')}</h2>
      {comments.data?.may_write && <CommentForm onPost={comments.post} onError={onError} />}
      {showComments && !comments.data && !comments.failed && (
        <p role="status" className="text-sm text-slate-600">{t('app.loading')}</p>
      )}
      {(timeline.length > 0 || ready) && (
        <ol className="card divide-y divide-slate-100 text-sm">
          {timeline.length === 0 && <li className="px-4 py-2 text-slate-500">{t(showComments ? 'comments.empty' : 'history.empty')}</li>}
          {timeline.map(({ kind, value }) => kind === 'comment' ? (
            <CommentLine key={`comment-${value.id}`} entry={value} onRemove={comments.remove} onError={onError} />
          ) : (
            <li key={`history-${value.id}`} className="px-4 py-2">
              <div className="flex flex-wrap justify-between gap-2">
                <span>
                  <span className="font-medium">{value.user}</span>{' '}
                  {t(`history.${value.action}`, { action: value.label ?? '' })}
                </span>
                <time className="text-slate-500">{moment(value.at)}</time>
              </div>
              <ChangeLines resource={resource} record={record} entry={value} named={named} />
              {value.revertible && <Undo resource={resource} id={id} event={value.id} onDone={onReverted} onError={onError} />}
            </li>
          ))}
        </ol>
      )}
      {comments.data?.before && (
        <button type="button" className="btn mt-3" disabled={comments.loadingOlder} onClick={comments.older}>
          {t('comments.older')}
        </button>
      )}
    </section>
  );
}
