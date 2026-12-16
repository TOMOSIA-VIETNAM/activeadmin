// What a value of a `status` field looks like: its state, and the colors of it.

import type { Field, State, Tone } from '../../api/api';
import { TONES } from './tones.ts';

const TONE: Record<State, Tone> = { loading: 'info', success: 'success', failed: 'danger', neutral: 'neutral' };

/** The state a value stands for; one the field didn't name is none in particular. */
export const stateOf = (field: Pick<Field, 'states'>, value: string): State => field.states?.[value] ?? 'neutral';

/** The colors of a chip in `state`, the same ones a colored choice of a select has. */
export const stateClass = (state: State): string => TONES[TONE[state]];
