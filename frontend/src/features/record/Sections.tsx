import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Field, Resource } from '../../api/api';
import { hasItemErrors } from '../../fields/values/repeater';
import { recall, remember } from '../../lib/stored';
import { t } from '../../lib/i18n';
import Icon from '../../components/Icon';

type Entry = { id: string; label: string };
const panelId = (index: number) => `sm-panel-${index}`;
const tabId = (index: number) => `sm-tab-${index}`;

type Props = {
  resource: Resource;
  /** The fields this page shows. */
  fields: Field[];
  render: (fields: Field[], side?: boolean) => ReactNode;
  /** Messages per field; the tab holding the first one is opened. */
  errors?: Record<string, string>;
  relatedSections?: Entry[];
};

/** Fields without a section first, then panels, then one bar of tabs; a sidebar goes beside them all. */
export default function Sections({ resource, fields, render, errors, relatedSections = [] }: Props) {
  const groups = resource.sections
    .map((section, index) => ({ ...section, index, fields: fields.filter((f) => f.section === index) }))
    .filter((g) => g.fields.length > 0);
  const loose = fields.filter((f) => f.section === null);
  const panels = groups.filter((g) => !g.tab && !g.side);
  const tabs = groups.filter((g) => g.tab);
  const side = groups.find((g) => g.side);
  const enabled = resource.section_nav;
  const menu = useRef<HTMLDetailsElement>(null);
  const entries = enabled ? [
    ...panels.map(({ index, label }) => ({ id: panelId(index), label })),
    ...tabs.map(({ index, label }) => ({ id: tabId(index), label })),
    ...relatedSections,
  ] : [];
  const place = `tab_${resource.name}`;
  const [chosen, setChosen] = useState<number | undefined>(() => tabs.find((g) => g.label === recall(place))?.index);
  const open = tabs.find((g) => g.index === chosen) ?? tabs[0];
  const failed = (list: Field[]) => list.some((f) => errors && (errors[f.key] || hasItemErrors(f.key, errors)));

  useEffect(() => {
    if (!enabled) return;
    // A pasted URL can arrive before the record and its anchor are rendered.
    const jump = () => {
      const target = document.getElementById(location.hash.slice(1));
      if (!target || !target.id.startsWith('sm-')) return;
      if (target.dataset.sectionTab !== undefined) setChosen(Number(target.dataset.sectionTab));
      target.focus({ preventScroll: true });
      target.scrollIntoView({ block: 'start' });
    };
    jump();
    window.addEventListener('hashchange', jump);
    return () => window.removeEventListener('hashchange', jump);
  }, [enabled]);

  // Don't leave a message hidden behind another tab.
  useEffect(() => {
    if (!errors || (open && failed(open.fields))) return;
    const first = tabs.find((g) => failed(g.fields));
    if (first) setChosen(first.index);
  }, [errors]);

  const main = (
    <div className="min-w-0 space-y-4">
      {loose.length > 0 && <div className="card">{render(loose)}</div>}
      {panels.map((g) => (
        <section key={g.index} id={enabled ? panelId(g.index) : undefined} tabIndex={enabled ? -1 : undefined}>
          <h2 className="mb-1.5 text-base font-semibold">{g.label}</h2>
          <div className="card">{render(g.fields)}</div>
        </section>
      ))}
      {open && (
        <div>
          <div role="tablist" className="mb-2 flex flex-wrap gap-1 border-b border-slate-200">
            {tabs.map((g) => (
              <button
                key={g.index}
                type="button"
                role="tab"
                id={enabled ? tabId(g.index) : undefined}
                data-section-tab={enabled ? g.index : undefined}
                aria-selected={g === open}
                onClick={() => {
                  setChosen(g.index);
                  remember(place, g.label);
                  if (enabled && location.hash.startsWith('#sm-tab-') && location.hash !== `#${tabId(g.index)}`) {
                    location.hash = tabId(g.index);
                  }
                }}
                className={`-mb-px cursor-pointer border-b-2 px-3 py-1.5 text-sm font-medium ${
                  g === open ? 'border-brand-600 text-brand-700' : 'border-transparent text-slate-500 hover:text-slate-800'
                }`}
              >
                {g.label}
                {failed(g.fields) && <span className="ms-1 text-red-600">•</span>}
              </button>
            ))}
          </div>
          {/* All stay on the page, so inputs keep their state. */}
          {tabs.map((g) => (
            <div key={g.index} role="tabpanel" hidden={g !== open}>
              <div className="card">{render(g.fields)}</div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
  return (
    <>
      {entries.length > 0 && (
        <details ref={menu} className="relative mb-3 w-fit max-w-full">
          <summary className="btn cursor-pointer select-none">
            <Icon name="list" />
            {t('section_nav.title')}
          </summary>
          <nav aria-label={t('section_nav.title')} className="card absolute z-30 mt-1 max-h-72 w-max min-w-full max-w-[min(20rem,80vw)] overflow-y-auto p-1 shadow-md">
            <ul>
              {entries.map(({ id, label }) => (
                <li key={id}>
                  <a
                    href={`#${id}`}
                    className="block rounded px-3 py-2 text-sm break-words hover:bg-slate-100"
                    onClick={(event) => {
                      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
                      if (menu.current) menu.current.open = false;
                    }}
                  >
                    {label}
                  </a>
                </li>
              ))}
            </ul>
          </nav>
        </details>
      )}
      {side ? (
        <div className="gap-4 space-y-4 lg:grid lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start lg:space-y-0">
          {main}
          <aside className="card">{render(side.fields, true)}</aside>
        </div>
      ) : main}
    </>
  );
}
