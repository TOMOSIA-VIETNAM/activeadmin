import { Fragment, useId, useRef, type ReactNode } from 'react';
import type { PageControl } from '../api/api';
import Icon from './Icon';
import { t } from '../lib/i18n';

type Props = {
  controls?: PageControl[];
  buttons: Record<string, ReactNode>;
  defaults?: string[];
  action?: (key: string) => ReactNode;
};

export function namedActions(controls?: PageControl[]): string[] {
  return controls?.flatMap((control) => control.kind === 'action' ? [control.key]
    : control.kind === 'group' ? namedActions(control.items) : []) ?? [];
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  const id = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  return (
    <div className="relative">
      <button ref={trigger} type="button" popoverTarget={id} className="btn">
        {label} <Icon name="chevrons" />
      </button>
      <div popover="auto" id={id} role="group" aria-label={label}
        className="popup fixed inset-auto m-0 flex max-w-[calc(100vw-1rem)] flex-wrap gap-2 rounded-md p-2"
        onToggle={(event) => {
          const at = trigger.current?.getBoundingClientRect();
          if (event.newState !== 'open' || !at) return;
          const panel = event.currentTarget;
          const below = at.bottom + 4;
          panel.style.top = `${Math.max(8, Math.min(below, innerHeight - panel.offsetHeight - 8))}px`;
          panel.style.left = `${Math.max(8, Math.min(at.left, innerWidth - panel.offsetWidth - 8))}px`;
        }}
        onClick={(event) => {
          if (event.currentTarget.contains(event.target as Node) && (event.target as HTMLElement).closest('a,button')) {
            event.currentTarget.hidePopover();
          }
        }}>
        {children}
      </div>
    </div>
  );
}

export default function PageToolbar({ controls, buttons, defaults = [], action }: Props) {
  if (!controls) return <>{defaults.map(key => <Fragment key={key}>{buttons[key]}</Fragment>)}</>;

  function render(items: PageControl[]): ReactNode[] {
    return items.flatMap(control => {
      if (control.kind === 'builtin' || control.kind === 'action') {
        const node = control.kind === 'builtin' ? buttons[control.key] : action?.(control.key);
        return node ? [<Fragment key={`${control.kind}:${control.key}`}>{node}</Fragment>] : [];
      }
      if (control.kind === 'group') {
        const children = render(control.items);
        return children.length ? [<Group key={`group:${control.label}`} label={control.label}>{children}</Group>] : [];
      }
      const external = /^https?:\/\//i.test(control.href);
      return [<a key={`link:${control.label}`} href={control.href} className="btn"
        target={external ? '_blank' : undefined} rel={external ? 'noopener noreferrer' : undefined}>
        {control.label}
        {external && <span aria-hidden="true">↗</span>}
      </a>];
    });
  }

  return <div role="group" aria-label={t('actions.page_controls')} className="contents">{render(controls)}</div>;
}
