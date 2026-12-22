import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import type { Field, Resource, Row } from '../../api/api';
import { hasItemErrors } from '../../fields/values/repeater';
import { recall, remember } from '../../lib/stored';
import { t } from '../../lib/i18n';
import Icon from '../../components/Icon';
import FieldCards from './FieldCards';

type Entry = { id: string; label: string };
const panelId = (index: number) => `sm-panel-${index}`;
const tabId = (key: number | string) => `sm-tab-${key}`;

type Props = {
  resource: Resource;
  /** The fields this page shows. */
  fields: Field[];
  render: (fields: Field[], side?: boolean) => ReactNode;
  /** Messages per field; the tab holding the first one is opened. */
  errors?: Record<string, string>;
  status?: Row['_sections'];
  linked?: boolean;
  revision?: number;
  renderDeferred?: (fields: Field[], index: number, manual: boolean) => ReactNode;
  relatedSections?: Entry[];
};

/** The sections that have something to show. */
const groupsOf = (resource: Resource, fields: Field[], status: Row['_sections']) => resource.sections
  .flatMap((section, index) => section && !status?.[index]?.hidden
    ? [{ ...section, index, fields: fields.filter((f) => f.section === index) }]
    : [])
  .filter((g) => g.fields.length > 0);
type Group = ReturnType<typeof groupsOf>[number];

const isAbove = (resource: Resource, { index }: Group) => index < (resource.header_after ?? 0);

function Panels({ groups, resource, linked, render }: Pick<Props, 'resource' | 'linked' | 'render'> & { groups: Group[] }) {
  return groups.map((g) => (
    <section key={g.index} id={linked ? panelId(g.index) : undefined} tabIndex={linked ? -1 : undefined}>
      {g.label && <h2 className="mb-1.5 text-base font-semibold">{g.label}</h2>}
      {g.description && <p className="mb-2 text-sm text-slate-600">{g.description}</p>}
      <FieldCards resource={resource} fields={g.fields} render={render} />
    </section>
  ));
}

/** The panels that go above the page's heading; nothing if there are none. */
export function PanelsAbove({ resource, fields, render, status, linked = true }: Pick<Props, 'resource' | 'fields' | 'render' | 'status' | 'linked'>) {
  const groups = groupsOf(resource, fields, status).filter((g) => isAbove(resource, g));
  return groups.length > 0 && (
    <div className="mb-4 space-y-4">
      <Panels groups={groups} resource={resource} linked={linked && resource.section_nav} render={render} />
    </div>
  );
}

/** Fields without a section first, then panels, then one bar of tabs; a sidebar goes beside them all. */
export default function Sections({ resource, fields, render, errors, status, linked = true, revision = 0, renderDeferred, relatedSections = [] }: Props) {
  const groups = groupsOf(resource, fields, status);
  const loose = fields.filter((f) => f.section === null);
  const panels = groups.filter((g) => !g.tab && !g.side);
  const tabs = groups.filter((g) => g.tab);
  const side = groups.find((g) => g.side);
  const enabled = linked && resource.section_nav;
  const uid = useId();
  const anchor = (group: typeof tabs[number]) => linked ? tabId(group.key ?? group.index) : `${uid}-tab-${group.index}`;
  const menu = useRef<HTMLDetailsElement>(null);
  const entries = enabled ? [
    ...panels.filter((g) => g.label).map(({ index, label }) => ({ id: panelId(index), label })),
    ...(side?.label ? [{ id: panelId(side.index), label: side.label }] : []),
    ...tabs.map((group) => ({ id: anchor(group), label: group.label })),
    ...relatedSections,
  ] : [];
  const place = `tab_${resource.name}`;
  const fromHash = () => linked ? tabs.find((group) =>
    location.hash === `#${anchor(group)}` || location.hash === `#${tabId(group.index)}`,
  ) : undefined;
  const [initial] = useState(() => {
    const remembered = linked && recall(place);
    return tabs.find((g) => (g.key ?? g.label) === remembered)?.index;
  });
  const [chosen, setChosen] = useState(() => fromHash()?.index ?? initial);
  const open = tabs.find((g) => g.index === chosen) ?? tabs[0];
  const [visited, setVisited] = useState({ revision, indices: [] as number[] });
  const failed = (list: Field[]) => list.some((f) => errors && (errors[f.key] || hasItemErrors(f.key, errors)));

  useEffect(() => {
    if (!linked) return;
    // A pasted URL can arrive before the record and its anchor are rendered.
    const jump = () => {
      const tab = fromHash();
      if (tab) setChosen(tab.index);
      else if (!location.hash) setChosen(initial);
      if (!tab && !enabled) return;
      const target = document.getElementById(tab ? anchor(tab) : location.hash.slice(1));
      if (!target || !target.id.startsWith('sm-')) return;
      target.focus({ preventScroll: true });
      target.scrollIntoView({ block: 'start' });
    };
    jump();
    window.addEventListener('hashchange', jump);
    return () => window.removeEventListener('hashchange', jump);
  }, [enabled, linked, tabs.map(anchor).join()]);

  useEffect(() => {
    if (!renderDeferred || !open?.loading) return;
    setVisited((seen) => {
      if (seen.revision !== revision) return { revision, indices: [open.index] };
      return seen.indices.includes(open.index) ? seen : { revision, indices: [...seen.indices, open.index] };
    });
  }, [open?.index, open?.loading, revision, !!renderDeferred]);

  // Don't leave a message hidden behind another tab.
  useEffect(() => {
    if (!errors || (open && failed(open.fields))) return;
    const first = tabs.find((g) => failed(g.fields));
    if (first) {
      setChosen(first.index);
      if (linked) history.replaceState(history.state, '', `#${anchor(first)}`);
    }
  }, [errors]);

  const main = (
    <div className="min-w-0 space-y-4">
      {loose.length > 0 && <div className="card">{render(loose)}</div>}
      <Panels groups={panels.filter((g) => !isAbove(resource, g))} resource={resource} linked={enabled} render={render} />
      {open && (
        <div>
          <div role="tablist" className="mb-2 flex flex-wrap gap-1 border-b border-slate-200">
            {tabs.map((g) => (
              <button
                key={g.index}
                type="button"
                role="tab"
                id={anchor(g)}
                aria-controls={`${anchor(g)}-content`}
                aria-selected={g === open}
                onClick={() => {
                  setChosen(g.index);
                  if (linked) {
                    remember(place, g.key ?? g.label);
                    if (location.hash !== `#${anchor(g)}`) location.hash = anchor(g);
                  }
                }}
                className={`-mb-px cursor-pointer border-b-2 px-3 py-1.5 text-sm font-medium ${
                  g === open ? 'border-brand-600 text-brand-700' : 'border-transparent text-slate-500 hover:text-slate-800'
                }`}
              >
                {g.label}
                {status?.[g.index]?.badge != null && (
                  <span className="ms-1 rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">{status[g.index].badge}</span>
                )}
                {failed(g.fields) && <span className="ms-1 text-red-600">•</span>}
              </button>
            ))}
          </div>
          {/* Eager inputs stay mounted so forms preserve their state. */}
          {tabs.map((g) => (
            <div key={g.index} id={`${anchor(g)}-content`} role="tabpanel" aria-labelledby={anchor(g)} hidden={g !== open}>
              {g.description && <p className="mb-2 text-sm text-slate-600">{g.description}</p>}
              {g.loading && renderDeferred
                ? (g === open || (visited.revision === revision && visited.indices.includes(g.index))) && renderDeferred(g.fields, g.index, g.loading === 'manual')
                : <FieldCards resource={resource} fields={g.fields} render={render} />}
            </div>
          ))}
        </div>
      )}
    </div>
  );
  const aside = side && (
    <aside id={enabled ? panelId(side.index) : undefined} tabIndex={enabled ? -1 : undefined} aria-label={side.label || undefined}>
      {side.label && <h2 className="mb-1.5 text-base font-semibold">{side.label}</h2>}
      <FieldCards resource={resource} fields={side.fields} render={(inside) => render(inside, true)} />
    </aside>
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
        <div className={`gap-4 space-y-4 lg:grid lg:items-start lg:space-y-0 ${side.start ? 'lg:grid-cols-[20rem_minmax(0,1fr)]' : 'lg:grid-cols-[minmax(0,1fr)_20rem]'}`}>
          {side.start && aside}
          {main}
          {!side.start && aside}
        </div>
      ) : main}
    </>
  );
}
