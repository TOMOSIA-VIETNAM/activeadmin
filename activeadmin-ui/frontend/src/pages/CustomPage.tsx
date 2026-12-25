import PageForm from './PageForm';
import { href } from '../app/route';
import { apiPath } from '../lib/panelPath';
import PageTitle from '../components/PageTitle';
import Crumbs from '../components/Crumbs';
import { useEffect, useRef, useState } from 'react';
import { type Page, request } from '../api/api';
import { t } from '../lib/i18n';

type Props = { page: Page; onError: (e: unknown) => void };

export default function CustomPage({ page, pages, query, onError }: Props & { pages: Page[]; query: string }) {
  const root = page.parent ?? page.key;
  const parent = page.parent ? pages.find((entry) => entry.key === page.parent) : undefined;
  const nav = pages.filter((entry) => entry.parent === root);
  const links = [...(page.breadcrumbs ?? []), ...(parent ? [{ label: parent.label, href: href(`_pages/${parent.key}`) }] : [])];
  const showScript = !page.form && (!page.navigation || !!window.activeadmin?.pages[page.key]);

  return (
    <>
      <Crumbs links={links} current={page.label} />
      <PageTitle text={page.label} />
      <h1 className="mb-3 text-xl font-semibold">{page.label}</h1>
      {nav.length > 0 && (
        <nav aria-label={t('page_form.navigation')} className="mb-4 flex flex-wrap gap-2 border-b border-slate-200 pb-3">
          {nav.map((entry) => <a key={entry.key} href={href(`_pages/${entry.key}`)}
            aria-current={entry.key === page.key ? 'page' : undefined}
            className={entry.key === page.key ? 'btn-primary' : 'btn'}>{entry.label}</a>)}
        </nav>
      )}
      {page.form && <PageForm page={page} record={new URLSearchParams(query).get('record')} onError={onError} />}
      {showScript && <ScriptPage page={page} onError={onError} />}
    </>
  );
}

/** A page the app's script draws, from data its server code loads. */
function ScriptPage({ page, onError }: Props) {
  const component = window.activeadmin?.pages[page.key];
  const [params, setParams] = useState<Record<string, string>>({});
  const [loaded, setLoaded] = useState<{ data: unknown }>();
  const [failed, setFailed] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    // A slower, older response must not overwrite a newer one.
    let stale = false;
    request<{ data: unknown }>(apiPath(`pages/${page.key}?${new URLSearchParams(params)}`))
      .then((next) => {
        if (!stale) setLoaded(next);
      })
      .catch(onError);
    return () => {
      stale = true;
    };
  }, [params]);

  useEffect(() => {
    const el = ref.current;
    if (!el || !loaded || !component) return;
    let leave: void | (() => void);
    try {
      leave = component.render(el, loaded.data, { reload: (next = {}) => setParams({ ...next }) });
    } catch (error) {
      console.error(error);
      setFailed(true);
    }
    return () => {
      leave?.();
      el.replaceChildren();
    };
  }, [loaded]);

  return (
    <>
      {!component && <p className="text-slate-500">{t('app.page_not_drawn')}</p>}
      {failed && <p className="text-red-600">{t('errors.page_failed')}</p>}
      <div ref={ref} />
    </>
  );
}
