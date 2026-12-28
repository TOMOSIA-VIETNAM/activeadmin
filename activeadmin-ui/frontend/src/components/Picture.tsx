import { useEffect, useState } from 'react';
import { blobOf } from '../api/api';

// No SVG: it can carry script.
const TYPES: Record<string, string> = {
  avif: 'image/avif',
  gif: 'image/gif',
  jpeg: 'image/jpeg',
  jpg: 'image/jpeg',
  png: 'image/png',
  webp: 'image/webp',
};

/** The type of a picture the browser can show, going by the file's name. */
export const imageType = (path: string): string | undefined => TYPES[path.split('.').pop()!.toLowerCase()];

/** Where to fetch the small version of the file at `url`. */
export const thumbnailOf = (url: string) => `${url}${url.includes('?') ? '&' : '?'}thumb=1`;

/**
 * A preview of an image file: one just picked, or one fetched from `source`
 * (an `<img src>` couldn't send the token). Shows nothing if it can't load.
 */
export default function Picture({ source, path, large, alt, className, position }: {
  source: string | Blob;
  path: string;
  large?: boolean;
  alt?: string;
  className?: string;
  /** The part to keep in view where it's cut to shape. */
  position?: string;
}) {
  const [src, setSrc] = useState<string>();

  useEffect(() => {
    let url: string | undefined;
    let gone = false;
    const load = typeof source === 'string' ? blobOf(large ? source : thumbnailOf(source)) : Promise.resolve(source);
    load
      .then((blob) => {
        if (gone) return;
        // Downloads are served as plain bytes, so say what they are.
        url = URL.createObjectURL(new Blob([blob], { type: imageType(path) }));
        setSrc(url);
      })
      .catch(() => {});
    return () => {
      gone = true;
      if (url) URL.revokeObjectURL(url);
      setSrc(undefined);
    };
  }, [source, path, large]);

  if (!src) return null;
  const size = large ? 'max-h-64 max-w-full' : 'size-7 object-cover';
  return <img src={src} alt={alt ?? path.split('/').pop()}
    className={className ?? `rounded-md border border-slate-200 ${size}`}
    style={{ objectPosition: position }}
    onError={() => setSrc(undefined)} />;
}
