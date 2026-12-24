import * as path from 'node:path';
import { defineConfig } from '@rspress/core';

// The pages are the Markdown files in ../docs, copied here by scripts/sync.mjs.
// The docs are the whole site, served at /activeadmin/. The home page carries
// the hero, the feature cards and the demos (theme/index.tsx).
export default defineConfig({
  root: path.join(__dirname, 'docs'),
  base: '/activeadmin/',
  globalStyles: path.join(__dirname, 'assets-style.css'),
  head: [
    ['meta', { name: 'theme-color', content: '#06080e' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'ActiveAdmin' }],
    ['meta', { property: 'og:title', content: 'ActiveAdmin: the admin panel, written in Rust' }],
    ['meta', { property: 'og:description', content: 'Describe your tables. Get an admin at /admin. Works with Loco and axum.' }],
    ['meta', { property: 'og:url', content: 'https://tomosia-vietnam.github.io/activeadmin/' }],
    ['meta', { property: 'og:image', content: 'https://tomosia-vietnam.github.io/activeadmin/images/products-desktop.jpg' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
  ],
  title: 'ActiveAdmin',
  description: 'Documentation for ActiveAdmin, the admin panel framework for Rust.',
  icon: '/logo.svg',
  logo: '/logo.svg',
  themeConfig: {
    darkMode: 'light',
    socialLinks: [
      { icon: 'github', mode: 'link', content: 'https://github.com/TOMOSIA-VIETNAM/activeadmin' },
    ],
    editLink: {
      docRepoBaseUrl: 'https://github.com/TOMOSIA-VIETNAM/activeadmin/tree/main/docs',
      text: 'Edit this page on GitHub',
    },
  },
});
