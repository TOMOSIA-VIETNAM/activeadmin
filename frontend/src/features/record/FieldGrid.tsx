import { Fragment, type ReactNode } from 'react';
import type { Field } from '../../api/api';
import { HeadingText } from '../../fields/widgets/HeadingText';
import { columnsOf, isStacked, spanOf } from './layout';

type Props = {
  fields: Field[];
  /** In the sidebar, whose narrow column leaves no room beside a label. */
  side?: boolean;
  /** One field's label and what it labels; `stacked` says the label goes above. */
  children: (field: Field, stacked: boolean) => ReactNode;
};

/** A card's fields: a row each, or side by side where their widths allow. */
export default function FieldGrid({ fields, side, children }: Props) {
  // If one field under a heading needs its label above it, they all do, but for one that says otherwise.
  const stacked = new Set<string>();
  let group: Field[] = [];
  const close = () => {
    if (group.some(isStacked)) group.forEach((f) => { if (f.stacked !== false) stacked.add(f.key); });
    group = [];
  };
  for (const f of fields) {
    if (f.kind === 'heading') close();
    else group.push(f);
  }
  close();
  // A row that doesn't fill the six columns gets a filler, so its rule runs the card's width.
  const fillers = new Map<string, number>();
  let used = 0;
  let last: Field | undefined;
  const fill = () => {
    if (last && used < 6) fillers.set(last.key, 6 - used);
    used = 0;
    last = undefined;
  };
  for (const f of fields) {
    if (f.kind === 'heading') { fill(); continue; }
    const width = columnsOf(f);
    if (used + width > 6) fill();
    used += width;
    last = f;
    if (used === 6) fill();
  }
  fill();
  // Each cell ends in a rule; the last row's is pushed out of the card.
  return (
    <div className="-mb-px grid grid-cols-1 overflow-hidden sm:grid-cols-6">
      {fields.map((f) => f.kind === 'heading' ? (
        <div key={f.key} role="heading" aria-level={f.section === null ? 2 : 3}
          className="col-span-full border-b border-slate-100 px-4 py-3 text-sm font-semibold text-slate-900">
          <HeadingText field={f} />
        </div>
      ) : (
        <Fragment key={f.key}>
          <div className={`min-w-0 border-b border-slate-100 ${spanOf(f)}`}>
            {children(f, side || stacked.has(f.key))}
          </div>
          {fillers.has(f.key) && <div aria-hidden="true" className="hidden border-b border-slate-100 sm:block" style={{ gridColumn: `span ${fillers.get(f.key)} / span ${fillers.get(f.key)}` }} />}
        </Fragment>
      ))}
    </div>
  );
}
