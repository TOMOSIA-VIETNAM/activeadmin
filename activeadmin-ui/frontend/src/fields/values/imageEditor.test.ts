import assert from 'node:assert/strict';
import test from 'node:test';
import { MOST_PIXELS, fitsRatio, nudged, outputSize, parseRatio, readPoint, renamed, sourceArea, uncroppable, writePoint } from './imageEditor.ts';

test('a cropped picture is in shape, as the server reads it', () => {
  const ratio = parseRatio('16:9')!;
  for (const [width, height] of [[1001, 563], [7, 4], [12000, 6750], [33, 19]]) {
    const [across, down] = outputSize(width, height, ratio);
    assert.ok(fitsRatio(across, down, ratio), `${across}×${down}`);
    assert.ok(across * down <= MOST_PIXELS);
  }
  assert.equal(fitsRatio(100, 58, ratio), false);
  const [across, down] = outputSize(12000, 4000, [3, 1]);
  assert.ok(across * down <= MOST_PIXELS && fitsRatio(across, down, [3, 1]));
  assert.equal(parseRatio(undefined), undefined);
});

test('a very large crop is scaled down, a small one is left alone', () => {
  assert.deepEqual(outputSize(800, 600), [800, 600]);
  assert.deepEqual(outputSize(8192, 8192), [4096, 4096]);
});

test('a selection stays inside the picture', () => {
  assert.deepEqual(sourceArea({ x: 25, y: 0, width: 75, height: 100 }, 401, 200), { x: 100, y: 0, width: 301, height: 200 });
});

test('moving pictures and drawings are not cropped', () => {
  const bytes = (text: string) => Uint8Array.from(text, (c) => c.charCodeAt(0));
  const chunk = (name: string) => `\0\0\0\0${name}\0\0\0\0`;
  assert.equal(uncroppable(bytes('GIF89a')), true);
  assert.equal(uncroppable(bytes('<svg xmlns="x">')), true);
  assert.equal(uncroppable(bytes(`\x89PNG\r\n\x1a\n${chunk('IHDR')}${chunk('acTL')}${chunk('IDAT')}`)), true);
  assert.equal(uncroppable(bytes(`\x89PNG\r\n\x1a\n${chunk('IHDR')}${chunk('IDAT')}`)), false);
  assert.equal(uncroppable(bytes('RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x02\0\0\0')), true);
  assert.equal(uncroppable(bytes('RIFF\0\0\0\0WEBPVP8 ')), false);
  assert.equal(uncroppable(bytes('\xff\xd8\xff')), false);
  // Cut off anywhere.
  assert.equal(uncroppable(bytes(`\x89PNG\r\n\x1a\n${chunk('IHDR')}\0\0`)), false);
  assert.equal(uncroppable(bytes('\x89PNG\r\n\x1a\n\xff\xff\xff\xffiCCP')), false);
});

test('a file written as another type is named for it', () => {
  assert.equal(renamed('a.b.webp', 'image/png'), 'a.b.png');
  assert.equal(renamed('photo', 'image/jpeg'), 'photo.jpg');
});

test('a focal point moves within the picture', () => {
  assert.deepEqual(readPoint(null), [50, 50]);
  assert.deepEqual(readPoint('30% 70.5%'), [30, 70.5]);
  assert.equal(writePoint(-3, 100.26), '0% 100%');
  assert.equal(nudged(null, 'ArrowLeft', 10), '40% 50%');
  assert.equal(nudged('1% 1%', 'ArrowUp', 10), '1% 0%');
  assert.equal(nudged(null, 'Enter', 1), undefined);
});
