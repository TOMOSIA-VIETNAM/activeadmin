import * as path from 'node:path';
import { defineConfig } from '@rspress/core';

// The pages are the Markdown files in ../docs, copied here by scripts/sync.mjs.
// The site is served at /activeadmin/docs/, next to the landing page, and
// builds into ../site/docs so that one Pages artifact holds both.
export default defineConfig({
  root: path.join(__dirname, 'docs'),
  base: '/activeadmin/docs/',
  outDir: path.join(__dirname, '../site/docs'),
  builderConfig: { output: { cleanDistPath: true } },
  globalStyles: path.join(__dirname, 'assets-style.css'),
  title: 'ActiveAdmin',
  description: 'Documentation for ActiveAdmin, the admin panel framework for Rust.',
  icon: '/logo.svg',
  logo: '/logo.svg',
  themeConfig: {
    darkMode: true,
    socialLinks: [
      { icon: 'github', mode: 'link', content: 'https://github.com/TOMOSIA-VIETNAM/activeadmin' },
    ],
    editLink: {
      docRepoBaseUrl: 'https://github.com/TOMOSIA-VIETNAM/activeadmin/tree/main/docs',
      text: 'Edit this page on GitHub',
    },
  },
});
