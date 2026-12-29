// Markdown shown as formatted text. The text is the user's or someone else's,
// so what comes out is cleaned: no scripts, no event handlers, no `javascript:`
// links. Pictures come only from this site, so reading a text never has the
// reader's browser call another.

import DOMPurify from 'dompurify';
import { marked } from 'marked';

/** Whether `address` is on this site: a picture from anywhere else would make the viewer's browser call it. */
const here = (address: string) => {
  try {
    return new URL(address, window.location.href).origin === window.location.origin;
  } catch {
    return false;
  }
};

// The panel's stylesheet is on the page, so a class could lay a text over the
// whole of it. The only one a text needs names a code block's language.
DOMPurify.addHook('uponSanitizeAttribute', (_node, data) => {
  if (data.attrName === 'class' && !/^language-\S+$/.test(data.attrValue)) data.keepAttr = false;
});

DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  // Links leave the panel, so they open in a tab of their own that can't reach back.
  if (node.tagName === 'A' && node.getAttribute('href')) {
    node.setAttribute('target', '_blank');
    node.setAttribute('rel', 'noopener noreferrer');
  }
  // Pictures only from this site, such as the panel's own uploads.
  if (node.tagName === 'IMG' && !here(node.getAttribute('src') ?? '')) node.remove();
  // The only control is a task list's box, which can't be ticked.
  if (node.tagName === 'INPUT') {
    if (node.getAttribute('type') === 'checkbox') node.setAttribute('disabled', '');
    else node.remove();
  }
});

/** What could restyle the panel, pass for one of its forms or load from elsewhere. */
const forbidden = {
  FORBID_TAGS: [
    'form', 'button', 'select', 'textarea', 'option', 'style',
    'video', 'audio', 'source', 'picture', 'track', 'image', 'feimage',
  ],
  FORBID_ATTR: ['style', 'srcset', 'background', 'poster'],
  // A `data-hotkey` would have a keyboard shortcut press the text's link.
  ALLOW_DATA_ATTR: false,
};

/** `text` as clean HTML. */
export function renderMarkdown(text: string): string {
  const html = marked.parse(text, { async: false, gfm: true, breaks: false });
  return DOMPurify.sanitize(html, forbidden);
}
