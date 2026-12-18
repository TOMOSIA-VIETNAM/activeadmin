import { defineConfig } from '@rsbuild/core';
import { pluginReact } from '@rsbuild/plugin-react';

// `dist/` is committed: the Rust crate embeds it, so apps using the panel
// don't need Node. Its files have no hash in their names, and the chunks are
// named after what is in them, so a change touches only the files it changes
// and two pull requests rarely collide. The server tells the browser by ETag
// when a file has changed (`src/web/assets.rs`).
export default defineConfig({
  plugins: [pluginReact()],
  html: {
    title: 'Admin',
    tags: [{ tag: 'script', attrs: { src: 'static/theme.js' }, head: true, append: false }],
  },
  output: {
    assetPrefix: '/admin/',
    legalComments: 'none',
    filenameHash: false,
  },
  tools: {
    rspack: { optimization: { chunkIds: 'named' } },
  },
  server: {
    base: '/admin',
    proxy: {
      '/admin/api': target(),
      '/admin/custom.js': target(),
      '/admin/custom.css': target(),
      '/api': target(),
    },
  },
});

function target() {
  return process.env.API_URL ?? 'http://localhost:5150';
}
