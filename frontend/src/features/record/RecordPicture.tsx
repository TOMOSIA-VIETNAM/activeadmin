import { useState } from 'react';
import type { RecordImage } from '../../api/api';
import Picture, { imageType } from '../../components/Picture';
import { t } from '../../lib/i18n';

function RemotePicture({ src, alt, className }: { src: string; alt: string; className: string }) {
  const [failed, setFailed] = useState(false);
  return !failed && <img src={src} alt={alt} className={className}
    loading="lazy" referrerPolicy="no-referrer" onError={() => setFailed(true)} />;
}

export default function RecordPicture({ image, recordUrl, kind, className, large }: {
  image: RecordImage | undefined;
  recordUrl: string;
  kind: 'avatar' | 'cover';
  className: string;
  large?: boolean;
}) {
  if (!image) return null;
  const alt = t(`record_image.${kind}`);
  if (typeof image === 'string') {
    return <RemotePicture key={image} src={image} alt={alt} className={className} />;
  }
  if (!imageType(image.path)) return null;
  const url = `${recordUrl}/files/${encodeURIComponent(image.field)}?${new URLSearchParams({ path: image.path })}`;
  return <Picture source={url} path={image.path} large={large} alt={alt} className={className} position={image.position} />;
}
