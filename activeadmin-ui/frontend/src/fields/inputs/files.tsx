import { useState } from 'react';
import { ApiError, fileName, upload, uploadDirect } from '../../api/api';
import FieldError from '../../components/FieldError';
import FilesInput from '../widgets/FilesInput';
import { t } from '../../lib/i18n';
import Picture, { imageType } from '../../components/Picture';
import { keepPicked, tooBig } from '../values/uploads';
import { useFocusBack } from '../widgets/useFocusBack';
import { useImageEditor } from '../widgets/useImageEditor';
import type { InputProps, Take } from './types';

function One({ field, controlId, record, value, onChange, uploadUrl, uploadRecord, savedUrl, onBusy, onError }: InputProps) {
  const [uploading, setUploading] = useState(false);
  const [picked, setPicked] = useState<{ path: string; file: File }>();
  // Said here, by the file: the top of a long form is out of sight.
  const [refused, setRefused] = useState('');
  const { prepare, editor } = useImageEditor(field);
  const input = useFocusBack(field.image_editor, uploading);
  const path = typeof value === 'string' ? value : '';
  // A new upload isn't on the record yet, so preview the file that was picked.
  const fresh = picked?.path === path;
  const denied = (action: 'upload' | 'download' | 'delete') => !!field.denied_files?.includes(action);
  const source = fresh ? picked?.file : denied('download') ? undefined : savedUrl;
  // A file just picked isn't the record's yet, so it can be taken off again.
  const kept = !!path && !fresh && denied('delete');

  const pick = async (chosen: File) => {
    setRefused('');
    setUploading(true);
    onBusy?.(true);
    try {
      const file = await prepare(chosen);
      if (!file) return;
      const big = tooBig(field, file);
      if (big) return setRefused(big);
      const path = await (field.direct_upload ? uploadDirect(uploadUrl, file, uploadRecord) : upload(uploadUrl, file));
      // For the focal point, which is marked on it before the record holds it.
      if (field.focal_point) keepPicked(path, file);
      setPicked({ path, file });
      onChange(path);
    } catch (e) {
      // Signed out is for the whole page to deal with.
      if (e instanceof ApiError && e.status === 401) onError(e);
      else setRefused(e instanceof ApiError ? Object.values(e.fields)[0] ?? e.message : (e as Error).message);
    } finally {
      setUploading(false);
      onBusy?.(false);
    }
  };

  return (
    <>
      <div className="relative flex flex-wrap items-center gap-3 text-sm">
        {source && imageType(path) && <Picture source={source} path={path} position={field.focal_point ? String(record?.[field.focal_point] ?? '') || undefined : undefined} />}
        {path && <span className="font-medium">{fileName(path)}</span>}
        {/* The browser's own control speaks its own language and forgets the saved file. */}
        {!denied('upload') && !kept && <>
        <input
          ref={input}
          id={controlId ?? field.key}
          type="file"
          accept={field.accept?.join(',') ?? (field.aspect_ratio ? 'image/*' : undefined)}
          className="peer sr-only"
          disabled={uploading}
          onChange={(e) => {
            if (e.target.files?.[0]) pick(e.target.files[0]);
            // So the same file can be picked again after removing it.
            e.target.value = '';
          }}
        />
        <label
          htmlFor={controlId ?? field.key}
          className="btn peer-focus-visible:outline-2 peer-focus-visible:outline-brand-500 peer-disabled:cursor-default peer-disabled:opacity-40"
        >
          {t(path ? 'form.replace_file' : 'form.choose_file')}
        </label>
        </>}
        {uploading && <span className="text-slate-400">{t('form.uploading')}</span>}
        {path && !field.required && !kept && (
          <button type="button" className="cursor-pointer text-red-600 hover:underline" onClick={() => { setRefused(''); onChange(null); }}>
            {t('form.remove_file')}
          </button>
        )}
      </div>
      <FieldError message={refused} />
      {editor}
    </>
  );
}

export const file: Take = (props) => <One {...props} />;

export const files: Take = ({ field, controlId, value, onChange, uploadUrl, uploadRecord, savedUrl, onBusy, onError }) => (
  <FilesInput
    field={field}
    controlId={controlId}
    value={Array.isArray(value) ? value.map(String) : []}
    onChange={onChange}
    uploadUrl={uploadUrl}
    uploadRecord={uploadRecord}
    savedUrl={savedUrl ? (path) => `${savedUrl}?${new URLSearchParams({ path })}` : undefined}
    onBusy={onBusy}
    onError={onError}
  />
);
