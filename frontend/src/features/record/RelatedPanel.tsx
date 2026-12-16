import { type ReactNode, useState } from 'react';
import { t } from '../../lib/i18n';
import { recall, remember } from '../../lib/stored';

type Props = { lazy?: boolean; preference: string; label: string; children: ReactNode };

/** The related list mounts only when its disclosure opens. */
export default function RelatedPanel({ lazy, preference, label, children }: Props) {
  const key = `related_panel:${preference}`;
  const [open, setOpen] = useState(() => Boolean(lazy && recall(key) === 'open'));
  if (!lazy) return children;
  return (
    <details
      open={open}
      onToggle={(event) => {
        const shown = event.currentTarget.open;
        setOpen(shown);
        remember(key, shown ? 'open' : 'closed');
      }}
    >
      <summary className="mb-3 cursor-pointer rounded-md border border-slate-200 bg-white px-3 py-2">
        <h2 className="inline text-lg font-semibold">{label}</h2>
        <span className="ml-2 text-sm text-brand-700">{t(open ? 'related_panel.collapse' : 'related_panel.load')}</span>
      </summary>
      {open && children}
    </details>
  );
}
