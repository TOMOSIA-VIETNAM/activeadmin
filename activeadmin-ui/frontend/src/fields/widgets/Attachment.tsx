import { useState } from 'react';
import { download, fileName } from '../../api/api';
import FieldError from '../../components/FieldError';
import Dialog from '../../components/Dialog';
import Picture, { imageType } from '../../components/Picture';
import { t } from '../../lib/i18n';

type Props = {
  /** Where the record holds it. */
  url: string;
  path: string;
  large?: boolean;
  interactive?: boolean;
  /** The user may not fetch it: only its name is shown. */
  locked?: boolean;
  /** The part to keep in view where the picture is cut to shape. */
  position?: string;
};

/**
 * One saved file: its picture if it is one, and a click to download it. A
 * `large` picture opens over the page instead, with the download in there.
 */
export default function Attachment({ url, path, large, interactive = true, locked, position }: Props) {
  const name = fileName(path);
  const image = imageType(path) !== undefined;
  // Said by the file it's about.
  const [failed, setFailed] = useState('');
  const [open, setOpen] = useState(false);
  const save = () => {
    setFailed('');
    download(url, name).catch((e) => setFailed(e.message));
  };
  if (locked) return <span className="break-all">{name}</span>;
  if (!interactive) {
    return <span className="inline-flex flex-wrap items-center gap-2">
      {image && <Picture source={url} path={path} large={large} position={position} />}{name}
    </span>;
  }
  if (image && large) {
    return (
      <span className="inline-flex flex-col items-start gap-2">
        <button type="button" className="cursor-zoom-in rounded-md" aria-label={t('files.enlarge', { name })} aria-haspopup="dialog" onClick={() => setOpen(true)}>
          <Picture source={url} path={path} large />
        </button>
        <button type="button" className="cursor-pointer break-all text-start text-brand-600 hover:underline" onClick={save}>{name}</button>
        <FieldError message={failed} />
        {open && (
          <Dialog title={name} wide formless closesOnBackdrop onCancel={() => setOpen(false)}>
            <div className="flex justify-center [&_img]:max-h-[70vh]">
              <Picture source={url} path={path} large />
            </div>
            <FieldError message={failed} />
            <div className="flex justify-end gap-2">
              <button type="button" className="btn" onClick={save}>{t('files.download')}</button>
              <button type="button" className="btn" onClick={() => setOpen(false)}>{t('actions.close')}</button>
            </div>
          </Dialog>
        )}
      </span>
    );
  }
  return (
    <span className="inline-flex flex-col items-start">
      <button
        type="button"
        title={name}
        className="flex cursor-pointer flex-col items-start gap-2 text-brand-600 hover:underline"
        onClick={save}
      >
        {image && <Picture source={url} path={path} large={large} position={position} />}
        {/* In the table, a picture speaks for itself. */}
        {(large || !image) && name}
      </button>
      <FieldError message={failed} />
    </span>
  );
}
