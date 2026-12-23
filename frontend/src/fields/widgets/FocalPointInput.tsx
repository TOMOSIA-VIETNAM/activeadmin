import { useEffect, useState } from 'react';
import { blobOf } from '../../api/api';
import { imageType } from '../../components/Picture';
import { t } from '../../lib/i18n';
import { nudged, readPoint, writePoint } from '../values/imageEditor';
import { pickedFile } from '../values/uploads';
import type { InputProps } from '../inputs/types';

/** The part of a picture to keep in view: clicked on it, moved with the arrow keys or typed. */
export default function FocalPointInput({ field, controlId = field.key, value, onChange, record, savedUrl }: InputProps) {
  const path = typeof record?.[field.focal_of!] === 'string' ? (record[field.focal_of!] as string) : '';
  const [src, setSrc] = useState<string>();
  const type = imageType(path);

  useEffect(() => {
    if (!type) return;
    let url: string | undefined;
    let gone = false;
    const picked = pickedFile(path);
    const load = picked ? Promise.resolve(picked) : savedUrl ? blobOf(savedUrl) : undefined;
    load?.then((blob) => {
      if (gone) return;
      url = URL.createObjectURL(new Blob([blob], { type }));
      setSrc(url);
    }).catch(() => {});
    return () => {
      gone = true;
      if (url) URL.revokeObjectURL(url);
      setSrc(undefined);
    };
  }, [path, savedUrl]);

  const [x, y] = readPoint(value);
  const marked = typeof value === 'string' && value !== '';
  const number = (name: 'across' | 'down', at: number) => (
    <label className="flex items-center gap-2 text-slate-600">
      {t(`focal_point.${name}`)}
      <input
        type="number"
        min={0}
        max={100}
        className="input w-20"
        disabled={field.readonly}
        value={marked ? at : ''}
        onChange={(e) => {
          if (e.target.value === '') return onChange(null);
          const typed = Number(e.target.value);
          onChange(name === 'across' ? writePoint(typed, y) : writePoint(x, typed));
        }}
      />
    </label>
  );

  if (!path) return <p className="py-2 text-sm text-slate-500">{t('focal_point.empty')}</p>;
  return (
    <div className="space-y-2 text-sm">
      {src && (
        <>
          <p className="text-slate-500">{t('focal_point.hint')}</p>
          <button
            type="button"
            id={controlId}
            className="relative block w-fit cursor-crosshair overflow-hidden rounded-md border border-slate-200"
            aria-label={`${t('focal_point.picture')}: ${writePoint(x, y)}`}
            disabled={field.readonly}
            onClick={(e) => {
              // A key press clicks too, without a place.
              if (!e.detail) return;
              const box = e.currentTarget.getBoundingClientRect();
              onChange(writePoint(((e.clientX - box.left) / box.width) * 100, ((e.clientY - box.top) / box.height) * 100));
            }}
            onKeyDown={(e) => {
              const next = nudged(value, e.key, e.shiftKey ? 10 : 1);
              if (!next) return;
              e.preventDefault();
              onChange(next);
            }}
          >
            <img src={src} alt="" className="block max-h-64 max-w-full" />
            <span aria-hidden="true" className="absolute size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-brand-500 shadow" style={{ left: `${x}%`, top: `${y}%` }} />
          </button>
        </>
      )}
      <div className="flex flex-wrap items-center gap-3">
        {number('across', x)}
        {number('down', y)}
        {marked && !field.readonly && (
          <button type="button" className="cursor-pointer text-slate-500 hover:text-red-600" onClick={() => onChange(null)}>
            {t('focal_point.clear')}
          </button>
        )}
      </div>
    </div>
  );
}
