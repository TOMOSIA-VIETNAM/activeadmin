import type { ReactNode } from 'react';
import type { Field } from '../../api/api';

/** An input with the button its field declares beside it, if it declares one. */
export default function AffixButton({ field, busy, onPress, children }: {
  field: Field;
  busy: boolean;
  onPress: () => void;
  children: ReactNode;
}) {
  if (!field.field_action) return <>{children}</>;
  return (
    <div className="flex items-start gap-2">
      <div className="min-w-0 flex-1">{children}</div>
      <button type="button" className="btn shrink-0" disabled={busy} aria-busy={busy} onClick={onPress}>
        {field.field_action.label}
      </button>
    </div>
  );
}
