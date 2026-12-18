import { useEffect, useRef, useState } from 'react';
import { locale, t } from '../../lib/i18n';

export default function CustomCard({ data, label, range }: {
  data: { component: string; value: unknown };
  label: string;
  range?: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [failed, setFailed] = useState(false);
  const language = locale();
  const renderer = window.stationmaster?.cards?.[data.component];

  useEffect(() => {
    const el = host.current;
    if (!el || typeof renderer?.render !== 'function') return;
    let cleanup: ReturnType<typeof renderer.render>;
    try {
      cleanup = renderer.render(el, structuredClone(data.value), { label, locale: language, range });
      setFailed(false);
    } catch (error) {
      console.error(error);
      el.replaceChildren();
      setFailed(true);
    }
    return () => {
      try {
        if (typeof cleanup === 'function') cleanup();
      } catch (error) {
        console.error(error);
      } finally {
        el.replaceChildren();
      }
    };
  }, [renderer, data, label, language, range]);

  const unavailable = failed || typeof renderer?.render !== 'function';
  return (
    <>
      <div ref={host} hidden={unavailable} className="mt-2" />
      {unavailable && <p role="status" className="mt-2 text-sm text-slate-600">{t('dashboard.custom_card_unavailable')}</p>}
    </>
  );
}
