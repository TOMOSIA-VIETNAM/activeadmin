import assert from 'node:assert/strict';
import { test } from 'node:test';
import { JSDOM } from 'jsdom';

// DOMPurify needs a page to work in, as the browser gives it.
(globalThis as { window?: unknown }).window = new JSDOM('', { url: 'https://panel.test/admin/' }).window;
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

test('keeps pictures from this site and drops the rest', () => {
  const html = renderMarkdown(
    '![mine](/admin/api/files/a.png) ![same](https://panel.test/b.png)\n\n![other](https://example.com/c.png) ![inline](data:image/png;base64,AAAA) ![proto](//example.com/d.png)',
  );
  assert.match(html, /src="\/admin\/api\/files\/a\.png"/);
  assert.match(html, /src="https:\/\/panel\.test\/b\.png"/);
  assert.doesNotMatch(html, /example\.com/);
  assert.doesNotMatch(html, /data:/);
});

test('links open in a tab that cannot reach back', () => {
  const html = renderMarkdown('[a](https://example.com)');
  assert.match(html, /target="_blank"/);
  assert.match(html, /rel="noopener noreferrer"/);
});

test('a text cannot restyle the panel, ask for a password or call another site', () => {
  const html = renderMarkdown([
    '<style>body { display: none }</style>',
    '<form action="https://evil.example"><input type="password" name="p"><button>Sign in</button></form>',
    '<img srcset="https://evil.example/x 1x"> <img src="/a.png" srcset="https://evil.example/y 1x">',
    '<video poster="https://evil.example/p" src="https://evil.example/v"></video>',
    '<p style="position: fixed; inset: 0; background: url(https://evil.example/z)">over</p>',
    '<table background="https://evil.example/b"><tr><td>cell</td></tr></table>',
  ].join('\n\n'));
  assert.doesNotMatch(html, /evil\.example/);
  assert.doesNotMatch(html, /<(style|form|input|button|video)/i);
  assert.doesNotMatch(html, /style=/i);
  assert.match(html, /over/);
  assert.match(html, /src="\/a\.png"/);
});

test('keeps the boxes of a task list', () => {
  const html = renderMarkdown('- [x] done\n- [ ] not yet');
  assert.match(html, /<input[^>]*type="checkbox"[^>]*>/);
});

test('a text cannot lay itself over the panel or answer a shortcut', () => {
  const html = renderMarkdown('<a href="https://evil.example" class="fixed inset-0 bg-white" data-hotkey="save">x</a>\n\n```rust\nfn main() {}\n```');
  assert.doesNotMatch(html, /fixed|data-hotkey/);
  assert.match(html, /class="language-rust"/);
});
