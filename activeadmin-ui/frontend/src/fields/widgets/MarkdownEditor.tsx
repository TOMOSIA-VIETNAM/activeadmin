import { useId, useMemo, useState } from 'react';
import { t } from '../../lib/i18n';
import { renderMarkdown } from '../../lib/markdown';

type Props = {
  id: string;
  value: string;
  onChange: (text: string) => void;
  /** Lines tall. */
  rows: number;
  label?: string;
};

/**
 * Markdown typed in a box, with a tab that shows it as it will read. Loaded
 * only when a form needs it.
 */
export default function MarkdownEditor({ id, value, onChange, rows, label }: Props) {
  const [preview, setPreview] = useState(false);
  const panel = useId();
  // Drawn only while it's looked at.
  const html = useMemo(() => (preview ? renderMarkdown(value) : ''), [preview, value]);
  const tab = (shown: boolean, name: string) => (
    <button
      type="button"
      role="tab"
      aria-selected={preview === shown}
      aria-controls={panel}
      className={`-mb-px border-b-2 px-3 py-1.5 text-sm ${preview === shown ? 'border-brand-600 font-medium text-brand-700' : 'border-transparent text-slate-500 hover:text-slate-700'}`}
      onClick={() => setPreview(shown)}
    >
      {name}
    </button>
  );
  return (
    <div>
      <div role="tablist" className="mb-2 flex gap-1 border-b border-slate-200">
        {tab(false, t('form.markdown_write'))}
        {tab(true, t('form.markdown_preview'))}
      </div>
      <div id={panel} role="tabpanel">
        {preview ? (
          <div className="input min-h-24 overflow-auto bg-slate-50" style={{ height: `${rows * 1.5 + 1}rem` }}>
            {value.trim() ? (
              // `renderMarkdown` has cleaned it.
              <div className="rich-text markdown text-sm" dangerouslySetInnerHTML={{ __html: html }} />
            ) : (
              <p className="text-sm text-slate-400">{t('form.markdown_empty')}</p>
            )}
          </div>
        ) : (
          <textarea
            id={id}
            name={id}
            aria-label={label}
            className="input font-mono"
            rows={rows}
            spellCheck={false}
            value={value}
            onChange={(e) => onChange(e.target.value)}
          />
        )}
      </div>
    </div>
  );
}
