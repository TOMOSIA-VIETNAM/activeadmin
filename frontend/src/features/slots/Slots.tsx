import { useEffect, useRef, useState } from 'react';
import type { Resource } from '../../api/api';
import { t } from '../../lib/i18n';

type Draw = (
  el: HTMLElement,
  subject: unknown,
  info: { resource: string; place: string },
) => void | (() => void);

/**
 * The app's content at one place on a resource page. A form slot is drawn
 * from the record the form opened with, so typing in the form leaves it
 * alone. A list or record page is drawn again when that data changes.
 */
export default function Slots({ resource, place, subject }: { resource: Resource; place: string; subject: unknown }) {
  const named = (resource.slots ?? []).filter((slot) => slot.place === place);
  if (!named.length || subject == null) return null;
  const stamp = place.startsWith('form') ? String((subject as { id?: unknown }).id ?? 'new') : JSON.stringify(subject);
  return (
    <div className="mb-4 space-y-3">
      {named.map((slot) => (
        <SlotHost key={`${place}/${slot.key}`} name={slot.key} place={place} resource={resource.name} subject={subject} stamp={stamp} />
      ))}
    </div>
  );
}

/** A menu slot. The script registered `name` under `window.stationmaster.slots`. */
export function MenuSlot({ name }: { name: string }) {
  return <SlotHost name={name} place="menu" resource="" subject={null} stamp="menu" />;
}

function SlotHost({ name, place, resource, subject, stamp }: {
  name: string;
  place: string;
  resource: string;
  subject: unknown;
  stamp: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const current = useRef(subject);
  current.current = subject;
  const [failed, setFailed] = useState(false);
  const draw: Draw | undefined = window.stationmaster?.slots?.[name]?.render;

  useEffect(() => {
    const el = host.current;
    if (!el || typeof draw !== 'function') return;
    let clean: ReturnType<Draw>;
    try {
      clean = draw(el, structuredClone(current.current), { resource, place });
      setFailed(false);
    } catch (error) {
      console.error(error);
      el.replaceChildren();
      setFailed(true);
    }
    return () => {
      try {
        if (typeof clean === 'function') clean();
      } catch (error) {
        console.error(error);
      } finally {
        el.replaceChildren();
      }
    };
  }, [draw, stamp, resource, place]);

  if (failed || typeof draw !== 'function') {
    return <p role="status" className="text-sm text-slate-600">{t('errors.slot_failed')}</p>;
  }
  return <div ref={host} />;
}
