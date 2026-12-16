import type { ReactNode } from 'react';
import type { Field } from '../../api/api';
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
  // Each cell ends in a rule; the last row's is pushed out of the card.
  return (
    <div className="-mb-px grid grid-cols-1 overflow-hidden sm:grid-cols-6">
      {fields.map((f) => (
        <div key={f.key} className={`min-w-0 border-b border-slate-100 ${spanOf(f)}`}>
          {children(f, side || isStacked(f))}
        </div>
      ))}
    </div>
  );
}
