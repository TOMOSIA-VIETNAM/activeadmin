import KeyValueInput from '../widgets/KeyValueInput';
import RepeaterInput from '../widgets/RepeaterInput';
import type { Take } from './types';

export const keyValue: Take = ({ field, controlId, value, onChange }) => (
  <KeyValueInput
    id={controlId ?? field.key}
    value={value}
    onChange={onChange}
    fixed={field.fixed_keys}
    keyLabel={field.key_label}
    valueLabel={field.value_label}
    hints={field.row_hints}
    addLabel={field.add_label}
    removeLabel={field.remove_label}
    disabled={field.readonly}
  />
);

export const repeater: Take = ({ field, controlId, value, onChange, errors, onReshape, onError }) => (
  <RepeaterInput field={field} controlId={controlId} value={value} onChange={onChange} errors={errors} onReshape={onReshape} onError={onError} />
);
