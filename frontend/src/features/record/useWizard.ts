import { useEffect, useRef, useState } from 'react';
import type { Field, Resource, Row } from '../../api/api';
import { firstWithError, STEP_HASH, type Step, stepsOf, stepToShow } from './steps';

type Options = {
  resource: Resource;
  fields: Field[];
  status?: Row['_sections'];
  /** The record has loaded, so the steps are settled. */
  ready: boolean;
  /** A saved record is edited in any order; a new one step by step. */
  free: boolean;
  /** The open step is in the address, so Back and Forward move between steps. */
  linked: boolean;
};

/** Where a form with steps is, or nothing if it has none. */
export function useWizard({ resource, fields, status, ready, free, linked }: Options) {
  const steps = stepsOf(resource.sections, fields, status);
  const fromAddress = () => (linked ? location.hash.slice(1) : '');
  const [asked, setAsked] = useState(fromAddress);
  const [furthest, setFurthest] = useState(-1);
  // Set by a move of the user's own, for the new step's heading to take focus.
  const moved = useRef(false);
  // What an answer from the server may still act on: not a step the user has
  // left, nor the address of another page.
  const showing = useRef<number>(undefined);
  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
    };
  }, []);
  const reached = Math.max(furthest, steps[0]?.index ?? -1);
  const current = stepToShow(steps, asked, reached, free);

  useEffect(() => {
    if (!linked) return;
    const follow = () => {
      moved.current = true;
      setAsked(fromAddress());
    };
    window.addEventListener('hashchange', follow);
    return () => window.removeEventListener('hashchange', follow);
  }, [linked]);

  /** Show `step` without a new entry in the browser's history. */
  const jump = (step: Step) => {
    if (gone.current) return;
    moved.current = false;
    if (linked) history.replaceState(history.state, '', `#${step.id}`);
    setAsked(step.id);
  };

  // An address naming a step that isn't open yet is put right.
  useEffect(() => {
    if (ready && current && asked.startsWith(STEP_HASH) && asked !== current.id) jump(current);
  }, [ready, asked, current?.id]);

  showing.current = current?.index;
  if (!current) return undefined;
  const at = steps.findIndex((step) => step.index === current.index);
  const open = (step: Step) => {
    moved.current = true;
    if (linked) location.hash = step.id;
    else setAsked(step.id);
  };
  return {
    steps,
    current,
    at,
    moved,
    free,
    previous: steps[at - 1],
    last: at === steps.length - 1,
    canOpen: (step: Step) => free || step.index <= reached,
    open,
    isOn: (step: Step) => !gone.current && showing.current === step.index,
    /** Go on from the step that was just checked. */
    pass: (step: Step) => {
      const next = steps.find((other) => other.index > step.index);
      if (!next) return;
      setFurthest((index) => Math.max(index, next.index));
      open(next);
    },
    /** What came after a changed field has to be passed again. */
    changed: (key: string) => {
      const step = steps.find((other) => other.fields.some((field) => field.key === key));
      if (step && !free) setFurthest((index) => Math.min(index, step.index));
    },
    /** Show the first step `errors` are about. */
    showErrors: (errors: Record<string, string>) => {
      const step = firstWithError(steps, errors);
      if (step) jump(step);
    },
  };
}

export type Wizard = NonNullable<ReturnType<typeof useWizard>>;
