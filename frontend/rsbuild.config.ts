import { defineConfig } from '@rsbuild/core';
import { pluginReact } from '@rsbuild/plugin-react';

const serverBase = process.env.ACTIVEADMIN_PATH ?? process.env.STATION_PATH ?? '/admin';
const panelBase = serverBase.replace(/\/$/, '');

// `dist/` is committed: the Rust crate embeds it, so apps using the panel
// don't need Node. Its files have no hash in their names, and the chunks are
// named after what is in them, so a change touches only the files it changes
// and two pull requests rarely collide. The server tells the browser by ETag
// when a file has changed (`src/web/assets.rs`).
export default defineConfig(({ command }) => ({
  plugins: [pluginReact()],
  html: {
    title: 'Admin',
    meta: command === 'dev' ? { 'activeadmin-path': panelBase } : undefined,
    tags: [{ tag: 'script', attrs: { src: 'static/theme.js' }, head: true, append: false }],
  },
  output: {
    assetPrefix: 'auto',
    legalComments: 'none',
    filenameHash: false,
  },
  tools: {
    rspack: { optimization: { chunkIds: 'named' } },
  },
  server: {
    base: serverBase,
    proxy: {
      [`${panelBase}/api`]: target(),
      [`${panelBase}/pictures`]: target(),
      [`${panelBase}/custom.js`]: target(),
      [`${panelBase}/custom.css`]: target(),
      '/api': target(),
    },
  },
}));

function target() {
  return process.env.API_URL ?? 'http://localhost:5150';
}
