import { useState } from 'react';
import { download, fileName } from '../../api/api';
import FieldError from '../../components/FieldError';
import Picture, { imageType } from '../../components/Picture';

type Props = {
  /** Where the record holds it. */
  url: string;
  path: string;
  large?: boolean;
  interactive?: boolean;
  /** The user may not fetch it: only its name is shown. */
  locked?: boolean;
};

/** One saved file: its picture if it is one, and a click to download it. */
export default function Attachment({ url, path, large, interactive = true, locked }: Props) {
  const name = fileName(path);
  const image = imageType(path) !== undefined;
  // Said by the file it's about.
  const [failed, setFailed] = useState('');
  if (locked) return <span className="break-all">{name}</span>;
  if (!interactive) {
    return <span className="inline-flex flex-wrap items-center gap-2">
      {image && <Picture source={url} path={path} large={large} />}{name}
    </span>;
  }
  return (
    <span className="inline-flex flex-col items-start">
      <button
        type="button"
        title={name}
        className="flex cursor-pointer flex-col items-start gap-2 text-brand-600 hover:underline"
        onClick={() => {
          setFailed('');
          download(url, name).catch((e) => setFailed(e.message));
        }}
      >
        {image && <Picture source={url} path={path} large={large} />}
        {/* In the table, a picture speaks for itself. */}
        {(large || !image) && name}
      </button>
      <FieldError message={failed} />
    </span>
  );
}
