import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const script = readFileSync(new URL('../../public/static/theme.js', import.meta.url), 'utf8');

function start(saved: string | null, locked = false, inaccessible = false, activeadminPath?: string, scriptPath?: string, name = 'activeadmin') {
  const dataset = { theme: 'auto', activeadminPath };
  runInNewContext(script, {
    document: { documentElement: { dataset, hasAttribute: () => locked }, currentScript: scriptPath ? { src: scriptPath } : undefined },
    URL,
    localStorage: {
      getItem: (key: string) => {
        if (inaccessible) throw new Error('Storage blocked');
        const seller = activeadminPath === '/seller' || scriptPath?.includes('/seller/');
        const at = (word: string) => seller ? `${word}_panel:/seller:${word}_theme` : `${word}_theme`;
        assert.ok([at('activeadmin'), at('station')].includes(key), key);
        if (key !== at(name)) return null;
        return saved;
      },
    },
  });
  return dataset.theme;
}

test('the head script uses a saved scheme before rendering', () => {
  assert.equal(start('dark'), 'dark');
  assert.equal(start('light'), 'light');
});

test('the head script keeps the default when the scheme is locked or storage is unusable', () => {
  assert.equal(start('dark', true), 'auto');
  assert.equal(start('unknown'), 'auto');
  assert.equal(start(null), 'auto');
  assert.equal(start('dark', false, true), 'auto');
});

test('the head script uses the current panel’s saved scheme', () => {
  assert.equal(start('dark', false, false, '/seller'), 'dark');
  assert.equal(start('dark', false, false, undefined, 'http://localhost:3000/seller/static/theme.js'), 'dark');
});

test('the head script reads a scheme saved under the old name', () => {
  assert.equal(start('dark', false, false, undefined, undefined, 'station'), 'dark');
  assert.equal(start('dark', false, false, '/seller', undefined, 'station'), 'dark');
});
