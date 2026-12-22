// Which steps a form has, which one to show, and what's wrong with them.

import type { Field, Resource, Row } from '../../api/api';

export type Step = {
  /** Its place among the resource's sections, which the server knows it by. */
  index: number;
  /** What the address says while it's open. */
  id: string;
  label: string;
  description?: string;
  fields: Field[];
};

/** Start of a step's place in the address. */
export const STEP_HASH = 'sm-step-';

/** The steps with something to fill in: not those hidden from this user or for this record. */
export const stepsOf = (sections: Resource['sections'], fields: Field[], status?: Row['_sections']): Step[] =>
  sections.flatMap((section, index) => {
    if (!section?.step || status?.[index]?.hidden) return [];
    const inside = fields.filter((field) => field.section === index);
    // A heading alone is nothing to fill in.
    if (!inside.some((field) => field.kind !== 'heading')) return [];
    return [{ index, id: `${STEP_HASH}${section.key ?? index}`, label: section.label, description: section.description, fields: inside }];
  });

/**
 * The step to show: the one asked for, or the first. Unless the user is `free`
 * to move about, no further than `reached`, the furthest step they've got to.
 */
export function stepToShow(steps: Step[], asked: string, reached: number, free: boolean): Step | undefined {
  const wanted = steps.find((step) => step.id === asked) ?? steps[0];
  if (free || !wanted || wanted.index <= reached) return wanted;
  return [...steps].reverse().find((step) => step.index <= reached) ?? steps[0];
}

/** Whether `errors` has something about one of `fields`, or a part of one. */
export const hasError = (fields: Field[], errors: Record<string, string>) =>
  Object.keys(errors).some((key) => fields.some((field) => key === field.key || key.startsWith(`${field.key}.`)));

/**
 * The first step a refusal is about. Records edited along with this one are
 * shown on the last step.
 */
export const firstWithError = (steps: Step[], errors: Record<string, string>): Step | undefined =>
  steps.find((step) => hasError(step.fields, errors))
  ?? (Object.keys(errors).some((key) => key.startsWith('_nested')) ? steps.at(-1) : undefined);

/** `errors` about the steps after `step`, which checking it says nothing about. */
export const errorsAfter = (steps: Step[], step: Step, errors: Record<string, string>) =>
  Object.fromEntries(Object.entries(errors).filter(([key, message]) =>
    steps.some((other) => other.index > step.index && hasError(other.fields, { [key]: message }))));

const blank = (value: unknown) =>
  value === undefined || value === null || (typeof value === 'string' && !value.trim()) || (Array.isArray(value) && !value.length);

/**
 * The fields marked as required that are still empty: the ones to say so about
 * without asking the server.
 */
export const blankRequired = (fields: Field[], values: Record<string, unknown>, locked: string[], editing: boolean) =>
  fields.filter((field) =>
    field.required && !field.derivation && !locked.includes(field.key)
    // An unticked box says "no", and a saved password or file is left as it is.
    && !['boolean', 'stamp', 'heading'].includes(field.kind)
    && !(editing && ['password', 'file', 'files'].includes(field.kind))
    && blank(values[field.key]));
