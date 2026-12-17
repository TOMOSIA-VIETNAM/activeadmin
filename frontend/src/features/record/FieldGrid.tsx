import type { ReactNode } from 'react';
import type { Field } from '../../api/api';
import { HeadingText } from '../../fields/widgets/HeadingText';
import { isStacked, spanOf } from './layout';

type Props = {
  fields: Field[];
  /** In the sidebar, whose narrow column leaves no room beside a label. */
  side?: boolean;
  /** One field's label and what it labels; `stacked` says the label goes above. */
  children: (field: Field, stacked: boolean) => ReactNode;
};

/** A card's fields: a row each, or side by side where their widths allow. */
export default function FieldGrid({ fields, side, children }: Props) {
  // If one field under a heading needs its label above it, they all do.
  const stacked = new Set<string>();
  let group: Field[] = [];
  const close = () => {
    if (group.some(isStacked)) group.forEach((f) => stacked.add(f.key));
    group = [];
  };
  for (const f of fields) {
    if (f.kind === 'heading') close();
    else group.push(f);
  }
  close();
  // Each cell ends in a rule; the last row's is pushed out of the card.
  return (
    <div className="-mb-px grid grid-cols-1 overflow-hidden sm:grid-cols-6">
      {fields.map((f) => f.kind === 'heading' ? (
        <div key={f.key} role="heading" aria-level={f.section === null ? 2 : 3}
          className="col-span-full border-b border-slate-100 px-4 py-3 text-sm font-semibold text-slate-900">
          <HeadingText field={f} />
        </div>
      ) : (
        <div key={f.key} className={`min-w-0 border-b border-slate-100 ${spanOf(f)}`}>
          {children(f, side || stacked.has(f.key))}
        </div>
      ))}
    </div>
  );
}
