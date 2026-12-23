// What the picture editor works out, apart from drawing it.

/** Most pixels a cropped picture has: the largest canvas every browser draws. */
export const MOST_PIXELS = 4096 * 4096;

export type Ratio = [across: number, down: number];

export function parseRatio(text: string | undefined): Ratio | undefined {
  const [across, down] = (text ?? '').split(':').map(Number);
  return across > 0 && down > 0 ? [across, down] : undefined;
}

/** Within a pixel of the shape, as the server reads it. */
export const fitsRatio = (width: number, height: number, [across, down]: Ratio) =>
  Math.abs(width * down - height * across) <= Math.max(across, down);

/**
 * The size to draw a cropped area at: no more than `MOST_PIXELS`, and exactly
 * in shape.
 */
export function outputSize(width: number, height: number, ratio?: Ratio): [number, number] {
  const scale = Math.min(1, Math.sqrt(MOST_PIXELS / (width * height)));
  const across = Math.max(1, Math.floor(width * scale));
  // Rounded down, so the canvas never passes the limit.
  const down = ratio ? (across * ratio[1]) / ratio[0] : height * scale;
  return [across, Math.max(1, Math.floor(down))];
}

/** A selection given in percent, in the picture's own pixels. */
export function sourceArea(crop: { x: number; y: number; width: number; height: number }, width: number, height: number) {
  const x = Math.round((crop.x / 100) * width);
  const y = Math.round((crop.y / 100) * height);
  return {
    x,
    y,
    width: Math.max(1, Math.min(width - x, Math.round((crop.width / 100) * width))),
    height: Math.max(1, Math.min(height - y, Math.round((crop.height / 100) * height))),
  };
}

/** Whether a canvas would lose something: a GIF's or a moving picture's frames, or an SVG's drawing. */
export function uncroppable(bytes: Uint8Array): boolean {
  const text = (at: number, length: number) => String.fromCharCode(...bytes.subarray(at, at + length));
  if (text(0, 3) === 'GIF') return true;
  if (text(0, 4) === 'RIFF' && text(8, 4) === 'WEBP') {
    // The extended header says whether it moves.
    return text(12, 4) === 'VP8X' && (bytes[20] & 2) !== 0;
  }
  if (text(1, 3) === 'PNG') {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    // An animated PNG says so before its first image data.
    for (let at = 8; at + 8 <= bytes.length; at += view.getUint32(at) + 12) {
      if (text(at + 4, 4) === 'acTL') return true;
      if (text(at + 4, 4) === 'IDAT') return false;
    }
    return false;
  }
  return /^\s*(<\?xml|<!--|<!DOCTYPE svg|<svg)/i.test(new TextDecoder().decode(bytes.subarray(0, 256)));
}

/** The types a crop can be written back as. */
export const CROPPABLE = ['image/jpeg', 'image/png', 'image/webp'];

/** `name` with the extension of `type`, for a browser that couldn't write the one asked for. */
export function renamed(name: string, type: string): string {
  const extension = type === 'image/jpeg' ? 'jpg' : type.split('/')[1];
  return `${name.replace(/\.[^.]*$/, '')}.${extension}`;
}

export type Point = [across: number, down: number];

const within = (n: number) => Math.min(100, Math.max(0, Math.round(n * 10) / 10));

/** A focal point as the server keeps it, `50% 30%`; the middle if there is none. */
export function readPoint(value: unknown): Point {
  const [x, y] = String(value ?? '').split(' ').map((part) => parseFloat(part));
  return [Number.isFinite(x) ? x : 50, Number.isFinite(y) ? y : 50];
}

export const writePoint = (x: number, y: number) => `${within(x)}% ${within(y)}%`;

/** Where an arrow key moves a point, or nothing for another key. */
export function nudged(value: unknown, key: string, step: number): string | undefined {
  const move = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[key];
  if (!move) return undefined;
  const [x, y] = readPoint(value);
  return writePoint(x + move[0] * step, y + move[1] * step);
}
