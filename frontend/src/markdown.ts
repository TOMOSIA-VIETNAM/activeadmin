// Markdown shown as formatted text. The text is the user's or someone else's,
// so what comes out is cleaned: no scripts, no event handlers, no `javascript:`
// links.

import DOMPurify from 'dompurify';
import { marked } from 'marked';

// Links leave the panel, so they open in a tab of their own that can't reach back.
DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  if (node.tagName === 'A' && node.getAttribute('href')) {
    node.setAttribute('target', '_blank');
    node.setAttribute('rel', 'noopener noreferrer');
  }
});

/** `text` as clean HTML. */
export function renderMarkdown(text: string): string {
  const html = marked.parse(text, { async: false, gfm: true, breaks: false });
  return DOMPurify.sanitize(html);
}
