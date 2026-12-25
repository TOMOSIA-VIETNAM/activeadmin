import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { List } from '../../api/api';
import { href } from '../../app/route';
import { locale, t } from '../../lib/i18n';
import { segment } from '../../lib/ids.ts';

export default function CustomListView({ kind, resource, data, children }: {
  kind: string;
  resource: string;
  data: List;
  children: ReactNode;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [failed, setFailed] = useState(false);
  const language = locale();
  const component = window.activeadmin?.views?.[kind];
  useEffect(() => {
    if (typeof component?.render !== 'function' || !host.current) return;
    const el = host.current;
    const { rows, page, total, total_pages, more } = data;
    let clean: ReturnType<typeof component.render>;
    try {
      clean = component.render(el, structuredClone(rows), {
        page, total, total_pages, more, resource, locale: language,
        href: (id) => href(`${resource}/${segment(id)}`),
      });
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
  }, [component, data, resource, language]);

  const fallback = failed || typeof component?.render !== 'function';
  return (
    <>
      <div ref={host} hidden={fallback} className="p-3" />
      {fallback && (
        <>
          <p role="status" className="border-b border-slate-200 p-3 text-sm text-slate-600">{t('list.custom_view_unavailable')}</p>
          {children}
        </>
      )}
    </>
  );
}
