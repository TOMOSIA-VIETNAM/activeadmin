import { lazy, Suspense, useState, type ReactNode } from 'react';
import type { Field } from '../../api/api';
import { t } from '../../lib/i18n';
import { CROPPABLE, fitsRatio, parseRatio, uncroppable } from '../values/imageEditor';

const ImageEditor = lazy(() => import('./ImageEditor'));

type Open = { file: File; url: string; done: (file: File | undefined) => void; fail: () => void };

/** The picture at `url`, once the browser has read it. */
function load(url: string): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = url;
  return image.decode().then(() => image);
}

/**
 * What stands between picking a file and sending it. `prepare` gives the file
 * to send, nothing if the user backed out, or fails saying why it can't be
 * sent. Draw `editor` beside the input.
 */
export function useImageEditor(field: Field): { prepare: (file: File) => Promise<File | undefined>; editor: ReactNode } {
  const [open, setOpen] = useState<Open>();

  const prepare = async (file: File) => {
    if (!field.image_editor) return file;
    const ratio = parseRatio(field.aspect_ratio);
    // Only the start: the file may be anything, of any size.
    const moving = uncroppable(new Uint8Array(await file.slice(0, 1024 * 1024).arrayBuffer()));
    // Without a shape to hold to, what can't be cropped goes as it is.
    if (!ratio && (moving || !CROPPABLE.includes(file.type))) return file;
    const url = URL.createObjectURL(file);
    try {
      const refuse = () => new Error(t(moving ? 'image_editor.cannot_crop' : 'image_editor.unreadable', { ratio: field.aspect_ratio ?? '' }));
      // The server can't measure a drawing, or a type it doesn't read.
      if (moving ? !/^image\/(gif|png|webp)$/.test(file.type) : !CROPPABLE.includes(file.type)) throw refuse();
      const image = await load(url).catch(() => undefined);
      if (!image) {
        if (ratio) throw refuse();
        return file;
      }
      if (moving) {
        if (ratio && fitsRatio(image.naturalWidth, image.naturalHeight, ratio)) return file;
        throw refuse();
      }
      return await new Promise<File | undefined>((resolve, reject) =>
        setOpen({ file, url, done: resolve, fail: () => reject(new Error(t('image_editor.failed'))) }));
    } finally {
      setOpen(undefined);
      URL.revokeObjectURL(url);
    }
  };

  const editor = open && (
    <Suspense fallback={null}>
      <ImageEditor key={open.url} file={open.file} url={open.url} ratio={parseRatio(field.aspect_ratio)} onDone={open.done} onFail={open.fail} />
    </Suspense>
  );
  return { prepare, editor };
}
