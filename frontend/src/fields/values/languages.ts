// The languages a `code` field can be written in, loaded as they're used.
// The names are those of `Language` in `resource/field/code.rs`.

import type { LanguageSupport } from '@codemirror/language';

const LOAD: Record<string, () => Promise<LanguageSupport>> = {
  json: () => import('@codemirror/lang-json').then((m) => m.json()),
  yaml: () => import('@codemirror/lang-yaml').then((m) => m.yaml()),
  html: () => import('@codemirror/lang-html').then((m) => m.html()),
  css: () => import('@codemirror/lang-css').then((m) => m.css()),
  javascript: () => import('@codemirror/lang-javascript').then((m) => m.javascript()),
  sql: () => import('@codemirror/lang-sql').then((m) => m.sql()),
  markdown: () => import('@codemirror/lang-markdown').then((m) => m.markdown()),
  rust: () => import('@codemirror/lang-rust').then((m) => m.rust()),
};

/** The colors for `language`, or nothing for plain text and ones not known. */
export const support = async (language?: string) => (language && LOAD[language] ? LOAD[language]() : undefined);
