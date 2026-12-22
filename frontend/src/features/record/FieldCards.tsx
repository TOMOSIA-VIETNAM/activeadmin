import type { ReactNode } from 'react';
import type { Field, Resource } from '../../api/api';
import { byCard } from './layout';

type Props = {
  resource: Resource;
  fields: Field[];
  render: (fields: Field[]) => ReactNode;
};

/** A section's fields: a card for those it holds itself, and one for each card declared inside it. */
export default function FieldCards({ resource, fields, render }: Props) {
  return (
    <div className="space-y-4">
      {byCard(fields).map(({ card, fields: inside }) => {
        const face = card === undefined ? null : resource.field_cards?.[card];
        return (
          <div key={inside[0].key} className="card">
            {face && (face.label || face.description) && (
              <div className="border-b border-slate-100 px-4 py-3">
                {face.label && <h3 className="text-sm font-semibold text-slate-900">{face.label}</h3>}
                {face.description && <p className="text-sm text-slate-600">{face.description}</p>}
              </div>
            )}
            {render(inside)}
          </div>
        );
      })}
    </div>
  );
}
