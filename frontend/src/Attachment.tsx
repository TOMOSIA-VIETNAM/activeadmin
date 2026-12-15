import { download, fileName } from './api';
import Picture, { imageType } from './Picture';

type Props = {
  /** Where the record holds it. */
  url: string;
  path: string;
  large?: boolean;
};

/** One saved file: its picture if it is one, and a click to download it. */
export default function Attachment({ url, path, large }: Props) {
  const name = fileName(path);
  const image = imageType(path) !== undefined;
  return (
    <button
      type="button"
      title={name}
      className="flex cursor-pointer flex-col items-start gap-2 text-brand-600 hover:underline"
      onClick={() => download(url, name).catch((e) => window.alert(e.message))}
    >
      {image && <Picture source={url} path={path} large={large} />}
      {/* In the table, a picture speaks for itself. */}
      {(large || !image) && name}
    </button>
  );
}
