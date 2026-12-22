import { useEffect, useState } from 'react';
import type { Field } from '../../api/api';
import { t } from '../../lib/i18n';
import Icon from '../../components/Icon';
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
  if (field.avatar) return <AvatarPreview field={field} value={value} />;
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

export const externalImageValue: Show = Object.assign(
  ({ field, value, large }: Parameters<Show>[0]) => {
    const preview = <Preview field={field} value={value} />;
    const email = field.kind === 'gravatar' && typeof value === 'string' ? value : undefined;
    // A picture alone doesn't say whose it is: the detail page names the address beside it, a list on hover.
    if (email && large) return <span className="inline-flex items-center gap-2">{preview}<span className="wrap-anywhere">{email}</span></span>;
    return email ? <span title={email}>{preview}</span> : preview;
  },
  { blank: (field: Field) => field.avatar
    ? <AvatarPreview field={field} value={undefined} />
    : <span className="text-slate-400">—</span> },
);

export const externalImageInput: Take = ({ field, controlId, value, onChange }) => (
  <ImageInput field={field} controlId={controlId} value={value} onChange={onChange} />
);

function ImageInput({ field, controlId, value, onChange }: {
  field: Field;
  controlId?: string;
  value: unknown;
  onChange: (value: string) => void;
}) {
  const text = String(value ?? '');
  const [preview, setPreview] = useState(text);
  useEffect(() => {
    const timer = setTimeout(() => setPreview(text), 250);
    return () => clearTimeout(timer);
  }, [text]);
  return (
    <div className="space-y-2">
      <input
        {...boxOf(field, controlId)}
        type={field.kind === 'gravatar' ? 'email' : 'url'}
        value={text}
        onChange={(event) => onChange(event.target.value)}
      />
      {(preview.trim() || field.avatar) && <Preview field={field} value={preview} />}
    </div>
  );
}

function AvatarPreview({ field, value }: { field: Field; value: unknown }) {
  const email = field.kind === 'gravatar' && typeof value === 'string' ? value.trim().toLowerCase() : '';
  const [hashed, setHashed] = useState<{ email: string; hash?: string }>();
  const canHash = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email) && Boolean(globalThis.crypto?.subtle);
  useEffect(() => {
    if (!canHash) return;
    let stale = false;
    crypto.subtle.digest('SHA-256', new TextEncoder().encode(email)).then((bytes) => {
      if (stale) return;
      const hash = Array.from(new Uint8Array(bytes), (byte) => byte.toString(16).padStart(2, '0')).join('');
      setHashed({ email, hash });
    }).catch(() => { if (!stale) setHashed({ email }); });
    return () => { stale = true; };
  }, [email, canHash]);

  const size = field.avatar?.size ?? 32;
  const hash = hashed?.email === email ? hashed.hash : undefined;
  const src = field.kind === 'gravatar'
    ? hash ? `https://gravatar.com/avatar/${hash}?d=404&s=${Math.min(size, 2048)}` : undefined
    : imageUrl(value);
  return <AvatarImage key={src} src={src} field={field} size={size} pending={canHash && hashed?.email !== email} />;
}

function AvatarImage({ field, src, size, pending }: { field: Field; src?: string; size: number; pending: boolean }) {
  const [failed, setFailed] = useState<string[]>([]);
  const fallback = pending ? undefined : imageUrl(field.avatar?.fallback);
  const picture = [src, fallback].find((url) => url && !failed.includes(url));
  const shape = field.avatar?.rounded ? 'rounded-full' : '';
  if (!picture) {
    return (
      <span
        role="img"
        aria-label={t('external_image.avatar_unavailable', { field: field.label })}
        className={`inline-flex items-center justify-center bg-slate-100 text-slate-500 ${shape}`}
        style={{ width: size, height: size }}
      >
        <Icon name="user" />
      </span>
    );
  }
  return (
    <img
      src={picture}
      alt={field.label}
      width={size}
      height={size}
      className={`inline-block max-w-full object-cover ${shape}`}
      style={{ aspectRatio: '1', height: 'auto' }}
      referrerPolicy="no-referrer"
      loading="lazy"
      onError={() => setFailed((current) => [...current, picture])}
    />
  );
}
