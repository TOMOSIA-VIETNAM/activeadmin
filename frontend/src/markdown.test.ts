import assert from 'node:assert/strict';
import { test } from 'node:test';
import { JSDOM } from 'jsdom';

// DOMPurify needs a page to work in, as the browser gives it.
(globalThis as { window?: unknown }).window = new JSDOM('').window;
const { renderMarkdown } = await import('./markdown.ts');

test('draws the usual marks', () => {
  const html = renderMarkdown('# Title\n\nSome **bold** and a [link](https://example.com).\n\n- one\n- two');
  assert.match(html, /<h1[^>]*>Title<\/h1>/);
  assert.match(html, /<strong>bold<\/strong>/);
  assert.match(html, /<li>two<\/li>/);
});

test('leaves out scripts, handlers and javascript links', () => {
  const html = renderMarkdown('<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[x](javascript:alert(1))');
  assert.doesNotMatch(html, /<script/i);
  assert.doesNotMatch(html, /onerror/i);
  assert.doesNotMatch(html, /javascript:/i);
  assert.match(html, />x<\/a>/);
});

test('links open in a tab that cannot reach back', () => {
  const html = renderMarkdown('[a](https://example.com)');
  assert.match(html, /target="_blank"/);
  assert.match(html, /rel="noopener noreferrer"/);
});
