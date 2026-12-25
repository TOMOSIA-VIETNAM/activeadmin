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
    ['meta', { property: 'og:image', content: 'https://tomosia-vietnam.github.io/activeadmin/images/social-preview.png' }],
    ['meta', { name: 'twitter:image', content: 'https://tomosia-vietnam.github.io/activeadmin/images/social-preview.png' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
  ],
  title: 'ActiveAdmin',
  description: 'Documentation for ActiveAdmin, the admin panel framework for Rust.',
  icon: '/logo.svg',
  logo: '/logo.svg',
  themeConfig: {
    darkMode: 'light',
    footer: {
      message: '<div class="aa-footer"><div class="aa-footer-col"><h3>Guide</h3><ul><li><a href="/activeadmin/getting-started">Getting started</a></li><li><a href="/activeadmin/features">Features</a></li><li><a href="/activeadmin/databases">Databases</a></li><li><a href="/activeadmin/upgrading">Upgrading</a></li></ul></div><div class="aa-footer-col"><h3>Build the panel</h3><ul><li><a href="/activeadmin/resources">Resources</a></li><li><a href="/activeadmin/fields">Fields</a></li><li><a href="/activeadmin/lists">Lists and search</a></li><li><a href="/activeadmin/permissions">Permissions</a></li></ul></div><div class="aa-footer-col"><h3>Connect</h3><ul><li><a href="/activeadmin/rest-api">REST API</a></li><li><a href="/activeadmin/webhooks">Webhooks</a></li><li><a href="/activeadmin/mcp">MCP server</a></li><li><a href="/activeadmin/generators">CLI generators</a></li></ul></div><div class="aa-footer-col"><h3>Community</h3><ul><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin">GitHub</a></li><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/issues">Issues</a></li><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/blob/main/ROADMAP.md">Roadmap</a></li><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/blob/main/CHANGELOG.md">Changelog</a></li><li><a href="https://crates.io/crates/activeadmin">crates.io</a></li></ul></div></div><p class="aa-footer-note">ActiveAdmin is free and open source software released under the MIT license.</p><p class="aa-footer-note">© 2026 tungnt1203. Maintained by TOMOSIA VIETNAM.</p>',
    },
    socialLinks: [
      { icon: 'github', mode: 'link', content: 'https://github.com/TOMOSIA-VIETNAM/activeadmin' },
    ],
    editLink: {
      docRepoBaseUrl: 'https://github.com/TOMOSIA-VIETNAM/activeadmin/tree/main/docs',
      text: 'Edit this page on GitHub',
    },
  },
});
