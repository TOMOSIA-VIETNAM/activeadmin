import { useEffect, useRef, useState } from 'react';
import { ReactCrop, centerCrop, makeAspectCrop, type PercentCrop } from 'react-image-crop';
import 'react-image-crop/dist/ReactCrop.css';
import Dialog from '../../components/Dialog';
import KeyHint from '../../components/KeyHint';
import { t } from '../../lib/i18n';
import { fitsRatio, outputSize, renamed, sourceArea, type Ratio } from '../values/imageEditor';

type Props = {
  file: File;
  /** The file as a URL the page can draw. */
  url: string;
  ratio?: Ratio;
  /** The cropped file, or nothing if the user backs out. */
  onDone: (file: File | undefined) => void;
  onFail: () => void;
};

const HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'] as const;
const WHOLE: PercentCrop = { unit: '%', x: 0, y: 0, width: 100, height: 100 };

export default function ImageEditor({ file, url, ratio, onDone, onFail }: Props) {
  const [crop, setCrop] = useState<PercentCrop>();
  const [writing, setWriting] = useState(false);
  const picture = useRef<HTMLImageElement>(null);
  const ready = !!crop && crop.width > 0 && crop.height > 0;

  const start = () => {
    const { width, height } = picture.current!;
    setCrop(ratio
      ? centerCrop(makeAspectCrop({ unit: '%', width: 100 }, ratio[0] / ratio[1], width, height), width, height)
      : WHOLE);
  };
  // So the arrow keys work at once.
  const started = !!crop;
  useEffect(() => {
    if (started) picture.current?.closest('dialog')?.querySelector<HTMLElement>('.ReactCrop__crop-selection')?.focus();
  }, [started]);

  const apply = () => {
    const image = picture.current;
    if (!image || !ready || writing) return;
    const { naturalWidth, naturalHeight } = image;
    const whole = crop.width > 99.9 && crop.height > 99.9;
    // Untouched, the file goes as it is.
    if (whole && (!ratio || fitsRatio(naturalWidth, naturalHeight, ratio))) return onDone(file);
    setWriting(true);
    const area = sourceArea(crop, naturalWidth, naturalHeight);
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = outputSize(area.width, area.height, ratio);
    // Drawn the way it's shown, turned as its Exif says.
    canvas.getContext('2d')?.drawImage(image, area.x, area.y, area.width, area.height, 0, 0, canvas.width, canvas.height);
    canvas.toBlob((blob) => {
      // Give the memory back at once.
      canvas.width = canvas.height = 0;
      if (!blob) return onFail();
      const name = blob.type === file.type ? file.name : renamed(file.name, blob.type);
      onDone(new File([blob], name, { type: blob.type }));
    }, file.type, 0.92);
  };

  const labels = Object.fromEntries(HANDLES.map((at) => [`${at}DragHandle`, t(`image_editor.handle_${at}`)]));

  return (
    <Dialog title={t('image_editor.title')} wide formless onCancel={() => onDone(undefined)}>
      <p className="text-slate-600">{t('image_editor.hint')}</p>
      {ratio && <p className="font-medium">{t('image_editor.ratio', { ratio: ratio.join(':') })}</p>}
      <div className="flex justify-center">
        <ReactCrop
          crop={crop}
          aspect={ratio && ratio[0] / ratio[1]}
          keepSelection
          ruleOfThirds
          ariaLabels={{ cropArea: t('image_editor.crop_area'), ...(labels as Record<`${(typeof HANDLES)[number]}DragHandle`, string>) }}
          onChange={(_, percent) => setCrop(percent)}
        >
          <img ref={picture} src={url} alt={file.name} onLoad={start} className="block max-h-[55vh] max-w-full" />
        </ReactCrop>
      </div>
      <div className="flex justify-end gap-2">
        <button type="button" className="btn" onClick={() => onDone(undefined)}>{t('actions.cancel')}</button>
        <button type="button" data-hotkey="save" className="btn-primary" disabled={!ready || writing} onClick={apply}>
          {t('image_editor.apply')} <KeyHint action="save" />
        </button>
      </div>
    </Dialog>
  );
}
