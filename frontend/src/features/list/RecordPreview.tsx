import { useEffect, useId, useRef, useState } from 'react';
import { ApiError, type Field, type Id, request, type Row, shortId } from '../../api/api';
import Icon from '../../components/Icon';
import { Value } from '../../fields';
import { FieldCaption } from '../../fields/widgets/FieldHints';
import { t } from '../../lib/i18n';

export type Preview = { fields: Field[]; row: Row };

/** A top-layer popup so the table's scrolling container cannot clip it. */
export default function RecordPreview({ id, recordUrl, onError }: {
  id: Id;
  recordUrl: string;
  onError: (error: unknown) => void;
}) {
  const popupId = useId();
  const label = t('preview.open', { id: shortId(id) });
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const pinned = useRef(false);
  const [open, setOpen] = useState(false);
  const [preview, setPreview] = useState<Preview>();
  const [failed, setFailed] = useState(false);

  const cancelLeave = () => clearTimeout(timer.current);
  const leave = () => {
    cancelLeave();
    if (!pinned.current) timer.current = setTimeout(() => popup.current?.hidePopover(), 160);
  };
  useEffect(() => () => clearTimeout(timer.current), []);

  useEffect(() => {
    if (!open) return;
    let current = true;
    request<Preview>(`${recordUrl}/preview`)
      .then((result) => { if (current) setPreview(result); })
      .catch((error) => {
        if (!current) return;
        if (error instanceof ApiError && error.status === 401) onError(error);
        else setFailed(true);
      });
    return () => { current = false; };
  }, [open, recordUrl, onError]);

  const place = () => {
    const at = trigger.current?.getBoundingClientRect();
    const box = popup.current;
    if (!at || !box) return;
    const gap = 6;
    const left = Math.max(gap, Math.min(at.left, window.innerWidth - box.offsetWidth - gap));
    const below = window.innerHeight - at.bottom;
    const above = below < box.offsetHeight + gap && at.top > below;
    const top = above ? Math.max(gap, at.top - box.offsetHeight - gap) : at.bottom + gap;
    Object.assign(box.style, { top: `${top}px`, left: `${left}px` });
  };
  useEffect(() => {
    if (!open) return;
    const box = popup.current;
    if (!box) return;
    const resize = new ResizeObserver(place);
    resize.observe(box);
    window.addEventListener('resize', place);
    window.addEventListener('scroll', place, true);
    return () => {
      resize.disconnect();
      window.removeEventListener('resize', place);
      window.removeEventListener('scroll', place, true);
    };
  }, [open]);

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="btn-icon"
        aria-label={label}
        popoverTarget={popupId}
        aria-expanded={open}
        onPointerEnter={(event) => {
          if (event.pointerType === 'touch') return;
          cancelLeave();
          popup.current?.showPopover();
        }}
        onPointerLeave={leave}
        onClick={(event) => {
          event.preventDefault();
          cancelLeave();
          if (open && pinned.current) popup.current?.hidePopover();
          else {
            pinned.current = true;
            popup.current?.showPopover();
          }
        }}
      >
        <Icon name="eye" />
      </button>
      <div
        ref={popup}
        id={popupId}
        popover="auto"
        role="region"
        aria-label={label}
        className="popup fixed inset-auto m-0 max-h-[50vh] w-72 max-w-[calc(100vw-1rem)] overflow-auto rounded-lg p-3 text-start text-sm whitespace-normal wrap-anywhere"
        onPointerEnter={cancelLeave}
        onPointerLeave={leave}
        onToggle={(event) => {
          const shown = event.newState === 'open';
          if (shown) place();
          else {
            pinned.current = false;
            setFailed(false);
            setPreview(undefined);
          }
          setOpen(shown);
        }}
      >
        {failed ? <p role="status">{t('preview.failed')}</p>
          : !preview ? <p role="status">{t('preview.loading')}</p>
          : !preview.fields.length ? <p>{t('preview.empty')}</p>
          : (
            <dl className="space-y-2">
              {preview.fields.map((field) => (
                <div key={field.key}>
                  <dt className="font-medium text-slate-600"><FieldCaption field={field} /></dt>
                  <dd><Value field={field} row={preview.row} recordUrl={recordUrl} large /></dd>
                </div>
              ))}
            </dl>
          )}
      </div>
    </>
  );
}
