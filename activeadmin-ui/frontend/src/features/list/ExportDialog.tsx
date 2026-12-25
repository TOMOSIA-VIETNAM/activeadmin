import { useState } from 'react';
import { downloadOrQueue, endpoint, type Id, type Resource } from '../../api/api';
import Dialog from '../../components/Dialog';
import { t } from '../../lib/i18n';
import { follow } from '../../lib/jobs';
import { joinIds } from '../../lib/ids.ts';

type Props = {
  resource: Resource;
  scopedColumns?: string[];
  /** The columns the user has on the list, if they chose which. */
  shown?: string[];
  /** What the list is showing, as the API's query parameters. */
  params: URLSearchParams;
  /** The rows ticked, which can be all that is exported. */
  selected: Id[];
  onClose: () => void;
  onError: (e: unknown) => void;
};

/** Which format, which columns, and whether only the rows ticked. */
export default function ExportDialog({ resource, scopedColumns, shown, params, selected, onClose, onError }: Props) {
  const { formats, columns: all } = resource.export!;
  const columns = scopedColumns
    ? scopedColumns.flatMap((key) => all.find((column) => column.key === key) ?? [])
    : all;
  const [format, setFormat] = useState(formats[0]);
  const [picked, setPicked] = useState(() => new Set(columns.map((c) => c.key)));
  const [onlySelected, setOnlySelected] = useState(selected.length > 0);

  const toggle = (key: string) =>
    setPicked((now) => {
      const next = new Set(now);
      if (!next.delete(key)) next.add(key);
      return next;
    });

  const run = () => {
    const asked = new URLSearchParams(params);
    asked.set('format', format);
    // All of them is what no `columns` means.
    if (picked.size < columns.length) asked.set('columns', columns.filter((c) => picked.has(c.key)).map((c) => c.key).join(','));
    if (onlySelected) asked.set('ids', joinIds(selected));
    onClose();
    downloadOrQueue(`${endpoint(resource)}/export?${asked}`, `${resource.name}.${format}`)
      .then((job) => job && follow(job))
      .catch(onError);
  };

  return (
    <Dialog title={t('export.title')} submit={t('export.download')} submitDisabled={picked.size === 0} onSubmit={run} onCancel={onClose}>
      {formats.length > 1 && (
        <fieldset className="flex flex-wrap items-center gap-4">
          <legend className="mb-1 font-medium">{t('export.format')}</legend>
          {formats.map((f) => (
            <label key={f} className="flex cursor-pointer items-center gap-2">
              <input type="radio" name="export-format" className="size-4 cursor-pointer accent-brand-600" checked={format === f} onChange={() => setFormat(f)} />
              {f.toUpperCase()}
            </label>
          ))}
        </fieldset>
      )}
      {columns.length === 0 ? <p role="status">{t('list.no_scope_columns')}</p> : (
        <fieldset>
          <legend className="mb-1 flex w-full items-center justify-between font-medium">
            {t('export.columns')}
            <button
              type="button"
              className="cursor-pointer text-sm font-normal text-brand-600 hover:underline"
              onClick={() => setPicked(new Set(picked.size === columns.length ? [] : columns.map((c) => c.key)))}
            >
              {t('export.all_columns')}
            </button>
            {shown && shown.length < columns.length && (
              <button
                type="button"
                className="cursor-pointer text-sm font-normal text-brand-600 hover:underline"
                onClick={() => setPicked(new Set(columns.filter((c) => shown.includes(c.key)).map((c) => c.key)))}
              >
                {t('export.shown_columns')}
              </button>
            )}
          </legend>
          <div className="grid max-h-60 grid-cols-2 gap-x-4 gap-y-1 overflow-y-auto">
            {columns.map((c) => (
              <label key={c.key} className="flex cursor-pointer items-center gap-2">
                <input type="checkbox" className="checkbox" checked={picked.has(c.key)} onChange={() => toggle(c.key)} />
                {c.label}
              </label>
            ))}
          </div>
        </fieldset>
      )}
      {selected.length > 0 && (
        <label className="flex cursor-pointer items-center gap-2">
          <input type="checkbox" className="checkbox" checked={onlySelected} onChange={(e) => setOnlySelected(e.target.checked)} />
          {t('export.only_selected', { count: selected.length })}
        </label>
      )}
    </Dialog>
  );
}
