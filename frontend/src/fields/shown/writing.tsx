import { lazy, Suspense } from 'react';
import { hexOf } from '../values/color';
import { t } from '../../lib/i18n';
import type { Show } from './types';

// The editor is bigger than the rest of the panel: fetch it only when needed.
const MarkdownView = lazy(() => import('../widgets/MarkdownView'));

/** The words of some HTML. Parsing this way runs nothing. */
export const textOf = (html: string) =>
  new DOMParser().parseFromString(html.replace(/<(br|\/div|\/p|\/li|\/h\d)>/g, '$& '), 'text/html').body.textContent ?? '';

export const richText: Show = ({ value, large }) =>
  // The server has already cleaned it.
  large ? <div className="rich-text" dangerouslySetInnerHTML={{ __html: String(value) }} /> : <>{textOf(String(value))}</>;

export const textarea: Show = ({ value }) => <span className="whitespace-pre-wrap">{String(value)}</span>;

export const markdown: Show = ({ value, large }) =>
  large ? (
    <Suspense fallback={<span className="text-slate-400">{t('app.loading')}</span>}>
      <MarkdownView text={String(value)} />
    </Suspense>
  ) : (
    <>{String(value)}</>
  );

export const code: Show = ({ value, large }) =>
  large ? (
    <pre className="overflow-x-auto rounded-md bg-slate-50 p-3 font-mono text-xs">{String(value)}</pre>
  ) : (
    <code className="font-mono text-xs">{String(value)}</code>
  );

/** A swatch of the color, and its hex. */
export const color: Show = ({ value }) => (
  <span className="inline-flex items-center gap-2">
    {/* Whatever isn't a color gets no swatch, rather than a style from outside. */}
    {hexOf(String(value)) && (
      <span aria-hidden className="inline-block size-4 rounded border border-slate-300" style={{ backgroundColor: hexOf(String(value)) }} />
    )}
    <span className="font-mono text-xs">{String(value)}</span>
  </span>
);

export const json: Show = ({ value }) => <pre className="overflow-x-auto text-xs">{JSON.stringify(value, null, 2)}</pre>;
