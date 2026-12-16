import { useRef } from 'react';
import { componentFor } from './Custom';
import Custom from './Custom';
import { withParents } from './values/depends';
import { useChoices } from './values/choices';
import { takes, type InputProps } from './inputs';

export function Input(given: InputProps) {
  // Choices that follow other fields are asked for with what those say.
  const props = { ...given, choicesUrl: withParents(given.choicesUrl, given.field, given.record) };
  const { field, value, onChange } = props;
  const edit = componentFor(field)?.edit;
  // Drawn once, so call whatever `onChange` is current by then.
  const latest = useRef(onChange);
  latest.current = onChange;
  const builtIn = field.dynamic && props.choicesUrl ? <Offered {...props} /> : <BuiltIn {...props} />;
  if (!edit) return builtIn;
  return (
    <Custom
      redraw={field.key}
      draw={(el) => edit(el, value, (v) => latest.current(v), { field })}
      fallback={builtIn}
    />
  );
}

/** A `select_from`, with the choices as they are now rather than at sign-in. */
function Offered(props: InputProps) {
  const { first } = useChoices(props.choicesUrl, props.onError);
  const options = first?.map((c) => ({ value: String(c.id), label: c.label, group: c.group }));
  return <BuiltIn {...props} field={options ? { ...props.field, options } : props.field} />;
}
function BuiltIn(props: InputProps) {
  return takes[props.field.kind](props);
}
