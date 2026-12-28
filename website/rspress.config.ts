import * as path from 'node:path';
import { defineConfig } from '@rspress/core';

// The pages are the Markdown files in ../docs, copied here by scripts/sync.mjs.
// The docs are the whole site. The home page carries the hero, the feature
// cards and the demos (theme/index.tsx).
const site = 'https://activeadmin.netlify.app';

export default defineConfig({
  root: path.join(__dirname, 'docs'),
  globalStyles: path.join(__dirname, 'assets-style.css'),
  head: [
    ['meta', { name: 'theme-color', content: '#06080e' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'ActiveAdmin' }],
    ['meta', { property: 'og:image', content: `${site}/images/social-preview.png` }],
    ['meta', { name: 'twitter:image', content: `${site}/images/social-preview.png` }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    // One address per page, so search engines do not index copies.
    (route) => ['link', { rel: 'canonical', href: `${site}${route.routePath}` }],
    (route) => ['meta', { property: 'og:url', content: `${site}${route.routePath}` }],
  ],
  title: 'ActiveAdmin',
  // Makes the sitemap's addresses absolute, as the protocol requires.
  siteOrigin: site,
  // For a page without its own, see descriptions in scripts/sync.mjs.
  description: 'ActiveAdmin is an admin panel framework for Rust. Describe your tables and get an admin at /admin. Works with Loco and axum.',
  icon: '/logo.svg',
  logo: '/logo.svg',
  logoText: 'ActiveAdmin',
  themeConfig: {
    darkMode: 'light',
    footer: {
      message: '<div class="aa-footer"><div class="aa-footer-col"><h3>Guide</h3><ul><li><a href="/getting-started">Getting started</a></li><li><a href="/features">Features</a></li><li><a href="/databases">Databases</a></li><li><a href="/upgrading">Upgrading</a></li></ul></div><div class="aa-footer-col"><h3>Build the panel</h3><ul><li><a href="/resources">Resources</a></li><li><a href="/fields">Fields</a></li><li><a href="/lists">Lists and search</a></li><li><a href="/permissions">Permissions</a></li></ul></div><div class="aa-footer-col"><h3>Connect</h3><ul><li><a href="/rest-api">REST API</a></li><li><a href="/webhooks">Webhooks</a></li><li><a href="/mcp">MCP server</a></li><li><a href="/generators">CLI generators</a></li></ul></div><div class="aa-footer-col"><h3>Community</h3><ul><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin">GitHub</a></li><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/issues">Issues</a></li><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/blob/main/ROADMAP.md">Roadmap</a></li><li><a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/blob/main/CHANGELOG.md">Changelog</a></li><li><a href="https://crates.io/crates/activeadmin">crates.io</a></li></ul></div></div><p class="aa-footer-note">ActiveAdmin is free and open source software released under the MIT license.</p><p class="aa-footer-note">© 2026 tungnt1203. Maintained by TOMOSIA VIETNAM.</p>',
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
