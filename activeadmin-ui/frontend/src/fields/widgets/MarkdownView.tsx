import { useMemo } from 'react';
import { renderMarkdown } from '../../lib/markdown';

/** Markdown as formatted text. Loaded only where one is shown. */
export default function MarkdownView({ text }: { text: string }) {
  const html = useMemo(() => renderMarkdown(text), [text]);
  // `renderMarkdown` has cleaned it.
  return <div className="rich-text markdown text-sm" dangerouslySetInnerHTML={{ __html: html }} />;
}
