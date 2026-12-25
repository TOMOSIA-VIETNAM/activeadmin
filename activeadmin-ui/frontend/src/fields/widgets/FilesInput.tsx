import { useRef, useState } from 'react';
import { ApiError, type Field, type Id, fileName, upload, uploadDirect } from '../../api/api';
import FieldError from '../../components/FieldError';
import { t } from '../../lib/i18n';
import Picture, { imageType } from '../../components/Picture';
import { tooBig } from '../values/uploads';
import { useFocusBack } from './useFocusBack';
import { useImageEditor } from './useImageEditor';

type Props = {
  field: Field;
  controlId?: string;
  value: string[];
  onChange: (value: string[]) => void;
  uploadUrl: string;
  uploadRecord?: Id;
  /** Where the record's saved file at a path can be fetched. */
  savedUrl?: (path: string) => string;
  onBusy?: (busy: boolean) => void;
  onError: (e: unknown) => void;
};

/** Several files: each can be taken off, and more picked at once. */
export default function FilesInput({ field, controlId = field.key, value, onChange, uploadUrl, uploadRecord, savedUrl, onBusy, onError }: Props) {
  const [uploading, setUploading] = useState(false);
  // New uploads aren't on the record yet, so preview what was picked.
  const [picked, setPicked] = useState<Record<string, File>>({});
  const [refused, setRefused] = useState('');
  const { prepare, editor } = useImageEditor(field);
  const input = useFocusBack(field.image_editor, uploading);
  // Files finish one at a time, and some may be taken off meanwhile.
  const latest = useRef(value);
  latest.current = value;

  const add = async (files: File[]) => {
    setRefused('');
    setUploading(true);
    onBusy?.(true);
    for (const chosen of files) {
      try {
        // One at a time: each may be cropped first.
        const file = await prepare(chosen);
        if (!file) continue;
        const big = tooBig(field, file);
        if (big) {
          setRefused(big);
          continue;
        }
        const path = await (field.direct_upload ? uploadDirect(uploadUrl, file, uploadRecord) : upload(uploadUrl, file));
        setPicked((known) => ({ ...known, [path]: file }));
        latest.current = [...latest.current, path];
        onChange(latest.current);
      } catch (e) {
        // Signed out is for the whole page to deal with.
        if (e instanceof ApiError && e.status === 401) onError(e);
        else setRefused(e instanceof ApiError ? Object.values(e.fields)[0] ?? e.message : (e as Error).message);
      }
    }
    setUploading(false);
    onBusy?.(false);
  };

  return (
    <>
      {value.length > 0 && (
        <ul className="mb-1 flex flex-wrap gap-3 text-sm">
          {value.map((path) => {
            const source = picked[path] ?? (field.denied_files?.includes('download') ? undefined : savedUrl?.(path));
            const removable = !!picked[path] || !field.denied_files?.includes('delete');
            return (
              <li key={path} className="flex items-center gap-2">
                {source && imageType(path) && <Picture source={source} path={path} />}
                <span className="font-medium">{fileName(path)}</span>
                {removable && <button
                  type="button"
                  className="cursor-pointer text-slate-500 hover:text-red-600"
                  aria-label={`${t('form.remove_file')} ${fileName(path)}`}
                  onClick={() => {
                    latest.current = latest.current.filter((other) => other !== path);
                    onChange(latest.current);
                  }}
                >
                  ✕
                </button>}
              </li>
            );
          })}
        </ul>
      )}
      {!field.denied_files?.includes('upload') && <div className="relative flex flex-wrap items-center gap-3 text-sm">
        {/* The browser's own control speaks its own language and forgets the saved files. */}
        <input
          ref={input}
          id={controlId}
          type="file"
          multiple
          accept={field.accept?.join(',') ?? (field.aspect_ratio ? 'image/*' : undefined)}
          className="peer sr-only"
          disabled={uploading}
          onChange={(e) => {
            const files = [...(e.target.files ?? [])];
            // So the same file can be picked again after removing it.
            e.target.value = '';
            if (files.length) add(files);
          }}
        />
        <label htmlFor={controlId} className="btn peer-focus-visible:ring-2 peer-focus-visible:ring-brand-500 peer-disabled:opacity-50">
          {t('form.choose_files')}
        </label>
        {uploading && <span className="text-slate-500">{t('form.uploading')}</span>}
      </div>}
      {refused && <FieldError message={refused} />}
      {editor}
    </>
  );
}
