import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const script = readFileSync(new URL('../../public/static/theme.js', import.meta.url), 'utf8');

function start(saved: string | null, locked = false, inaccessible = false) {
  const dataset = { theme: 'auto' };
  runInNewContext(script, {
    document: { documentElement: { dataset, hasAttribute: () => locked } },
    localStorage: {
      getItem: () => {
        if (inaccessible) throw new Error('Storage blocked');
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
