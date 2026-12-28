import { type ReactNode, useEffect, useId, useRef } from 'react';
import type { Field, Resource } from '../../api/api';
import Icon from '../../components/Icon';
import { focusField } from '../../fields/values/autofocus';
import { t } from '../../lib/i18n';
import FieldCards from './FieldCards';
import { hasError } from './steps';
import type { Wizard } from './useWizard';

type Props = {
  resource: Resource;
  wizard: Wizard;
  render: (fields: Field[]) => ReactNode;
  errors: Record<string, string>;
  /** A step is being checked or the record saved. */
  busy: boolean;
};

/** The progress through a form's steps, and the fields of the open one. */
export default function FormSteps({ resource, wizard, render, errors, busy }: Props) {
  const { steps, current, at, moved } = wizard;
  const id = useId();
  const root = useRef<HTMLDivElement>(null);

  // The fields weren't there yet when the form first looked for one to focus.
  useEffect(() => focusField(root.current?.closest('form') ?? null), []);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    const heading = document.getElementById(`${id}-${current.index}`);
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView({ block: 'nearest' });
  }, [current.index]);

  return (
    <div ref={root} className="space-y-4">
      <nav aria-label={t('wizard.progress')} className="card px-2 py-2">
        <ol className="flex flex-wrap gap-1">
          {steps.map((step, position) => {
            const open = step.index === current.index;
            const failed = hasError(step.fields, errors);
            // On a saved record every step is filled in already.
            const done = !open && !failed && !wizard.free && position < at;
            return (
              <li key={step.index} className="sm:min-w-0 sm:flex-1">
                <button
                  type="button"
                  aria-current={open ? 'step' : undefined}
                  disabled={busy || !wizard.canOpen(step)}
                  onClick={() => wizard.open(step)}
                  className={`flex w-full min-h-10 cursor-pointer items-center gap-2 rounded-md px-2 py-1 text-start text-sm disabled:cursor-default ${
                    open ? 'bg-slate-100 font-semibold text-slate-900' : 'text-slate-600 enabled:hover:bg-slate-50'
                  }`}
                >
                  <span aria-hidden="true" className={`grid size-6 shrink-0 place-items-center rounded-full border text-xs font-semibold ${
                    failed ? 'border-red-600 text-red-600'
                      : open ? 'border-brand-button bg-brand-button text-on-dark'
                        : done ? 'border-brand-600 text-brand-700' : 'border-slate-300 text-slate-500'
                  }`}>
                    {failed ? '!' : done ? <Icon name="check" /> : position + 1}
                  </span>
                  <span className="sr-only min-w-0 wrap-anywhere sm:not-sr-only">{step.label}</span>
                  {(failed || done) && <span className="sr-only">{t(failed ? 'wizard.has_errors' : 'wizard.completed')}</span>}
                </button>
              </li>
            );
          })}
        </ol>
      </nav>
      {/* Every step stays mounted, so what's typed and uploading carries on. */}
      {steps.map((step, position) => (
        <section key={step.index} hidden={step.index !== current.index} aria-labelledby={`${id}-${step.index}`}>
          <p className="text-xs text-slate-500">{t('wizard.position', { number: position + 1, total: steps.length })}</p>
          <h2 id={`${id}-${step.index}`} tabIndex={-1} className="mb-1.5 scroll-mt-16 text-base font-semibold outline-none">{step.label}</h2>
          {step.description && <p className="mb-2 text-sm text-slate-600">{step.description}</p>}
          <FieldCards resource={resource} fields={step.fields} render={render} />
        </section>
      ))}
    </div>
  );
}
