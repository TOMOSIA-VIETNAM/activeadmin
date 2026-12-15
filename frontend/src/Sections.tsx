import { type ReactNode, useEffect, useState } from 'react';
import type { Field, Resource } from './api';
import { hasItemErrors } from './repeater';
import { recall, remember } from './stored';

type Props = {
  resource: Resource;
  /** The fields this page shows. */
  fields: Field[];
  render: (fields: Field[], side?: boolean) => ReactNode;
  /** Messages per field; the tab holding the first one is opened. */
  errors?: Record<string, string>;
};

/** Fields without a section first, then panels, then one bar of tabs; a sidebar goes beside them all. */
export default function Sections({ resource, fields, render, errors = {} }: Props) {
  const groups = resource.sections
    .map((section, index) => ({ ...section, index, fields: fields.filter((f) => f.section === index) }))
    .filter((g) => g.fields.length > 0);
  const loose = fields.filter((f) => f.section === null);
  const panels = groups.filter((g) => !g.tab && !g.side);
  const tabs = groups.filter((g) => g.tab);
  const side = groups.find((g) => g.side);
  const place = `tab_${resource.name}`;
  const [chosen, setChosen] = useState<number | undefined>(() => tabs.find((g) => g.label === recall(place))?.index);
  const open = tabs.find((g) => g.index === chosen) ?? tabs[0];
  const failed = (list: Field[]) => list.some((f) => errors[f.key] || hasItemErrors(f.key, errors));

  // Don't leave a message hidden behind another tab.
  useEffect(() => {
    if (open && failed(open.fields)) return;
    const first = tabs.find((g) => failed(g.fields));
    if (first) setChosen(first.index);
  }, [errors]);

  const main = (
    <div className="min-w-0 space-y-4">
      {loose.length > 0 && <div className="card">{render(loose)}</div>}
      {panels.map((g) => (
        <section key={g.index}>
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
                aria-selected={g === open}
                onClick={() => {
                  setChosen(g.index);
                  remember(place, g.label);
                }}
                className={`-mb-px cursor-pointer border-b-2 px-3 py-1.5 text-sm font-medium ${
                  g === open ? 'border-brand-600 text-brand-700' : 'border-transparent text-slate-500 hover:text-slate-800'
                }`}
              >
                {g.label}
                {failed(g.fields) && <span className="ml-1 text-red-600">•</span>}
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
  if (!side) return main;
  return (
    <div className="gap-4 space-y-4 lg:grid lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start lg:space-y-0">
      {main}
      <aside className="card">{render(side.fields, true)}</aside>
    </div>
  );
}
