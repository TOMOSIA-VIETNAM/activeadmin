import { useState } from 'react';
import type { Field } from '../../api/api';
import { t } from '../../lib/i18n';
import { boxOf, type Take } from '../inputs/types';
import type { Show } from '../shown/types';

function imageUrl(value: unknown): string | undefined {
  const text = typeof value === 'string' ? value.trim() : '';
  if (!/^https?:\/\//i.test(text) || /\s/.test(text)) return undefined;
  try {
    const url = new URL(text);
    if (url.hostname && !url.username && !url.password) return text;
  } catch {
    return undefined;
  }
}

function Preview({ field, value }: { field: Field; value: unknown }) {
  const src = imageUrl(value);
  if (!src) return <span className="text-sm text-slate-500">{t('external_image.unavailable', { field: field.label })}</span>;
  return <RemoteImage key={src} src={src} field={field} />;
}

function RemoteImage({ field, src }: { field: Field; src: string }) {
  const [failed, setFailed] = useState(false);
  const { width, height, radius } = field.image_size ?? { width: 40, height: 40, radius: 0 };
  if (failed) return <span className="text-sm text-slate-500">{t('external_image.unavailable', { field: field.label })}</span>;
  return (
    <img
      src={src}
      alt={field.label}
      width={width}
      height={height}
      style={{ borderRadius: radius, aspectRatio: `${width} / ${height}`, height: 'auto' }}
      className="inline-block max-w-full object-cover"
      referrerPolicy="no-referrer"
      loading="lazy"
      onError={() => setFailed(true)}
    />
  );
}

export const externalImageValue: Show = ({ field, value }) => <Preview field={field} value={value} />;

export const externalImageInput: Take = ({ field, value, onChange }) => (
  <ImageInput field={field} value={value} onChange={onChange} />
);

function ImageInput({ field, value, onChange }: { field: Field; value: unknown; onChange: (value: string) => void }) {
  const text = String(value ?? '');
  const [typing, setTyping] = useState(false);
  return (
    <div className="space-y-2">
      <input
        {...boxOf(field)}
        type="url"
        value={text}
        onFocus={() => setTyping(true)}
        onBlur={() => setTyping(false)}
        onChange={(event) => onChange(event.target.value)}
      />
      {!typing && text.trim() && <Preview field={field} value={text} />}
    </div>
  );
}
