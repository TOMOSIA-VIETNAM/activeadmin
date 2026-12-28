import { useState } from 'react';
import type { Callout } from '../api/api';
import { key, shown } from '../lib/calloutList';
import { t } from '../lib/i18n';
import { recallList, rememberList, toggled } from '../lib/stored';
import { TONES } from '../fields/values/tones';

const CLOSED = 'callouts_closed';

/**
 * The app's boxes of words. `scope` says where they are (a resource's name, or
 * `*` for the whole panel); `holding` is what a record's page was told holds for it.
 */
export default function Callouts({ all, scope, holding }: { all: Callout[]; scope: string; holding?: string[] }) {
  const [closed, setClosed] = useState(() => recallList(CLOSED));
  const close = (c: Callout) => {
    const next = toggled(closed, key(scope, c));
    setClosed(next);
    rememberList(CLOSED, next);
  };
  const visible = shown(all, scope, closed, holding);
  if (!visible.length) return null;
  return (
    <div className="mb-3 space-y-2">
      {visible.map((c) => (
        <div
          key={c.id}
          role={c.tone === 'danger' || c.tone === 'warning' ? 'alert' : 'status'}
          className={`flex items-start gap-3 rounded-md px-3 py-2 text-sm ring-1 ${TONES[c.tone]}`}
        >
          <p className="flex-1">
            {c.text}
            {c.link && (
              <>
                {' '}
                <a href={c.link.url} className="font-medium underline">
                  {c.link.label}
                </a>
              </>
            )}
          </p>
          {c.dismissible && (
            <button type="button" aria-label={t('callout.dismiss')} onClick={() => close(c)} className="cursor-pointer px-1 text-base leading-none opacity-60 hover:opacity-100">
              ×
            </button>
          )}
        </div>
      ))}
    </div>
  );
}
