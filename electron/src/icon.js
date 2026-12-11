// Draws the app icon (rounded square, coral-to-violet gradient, white play mark)
// in code, so the app needs no image files.
const { nativeImage } = require('electron');

const cache = new Map();

function appIcon(size) {
  if (cache.has(size)) return cache.get(size);
  const buf = Buffer.alloc(size * size * 4);
  const r = size * 0.22; // corner radius
  const from = [255, 94, 98];
  const to = [124, 77, 255];
  // Play triangle
  const ax = size * 0.39, ay = size * 0.3;
  const bx = size * 0.39, by = size * 0.7;
  const cx = size * 0.72, cy = size * 0.5;
  const edge = (x0, y0, x1, y1, x, y) => (x1 - x0) * (y - y0) - (y1 - y0) * (x - x0);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      // Coverage of the rounded square, with a one-pixel soft edge.
      const dx = Math.max(r - x - 0.5, 0, x + 0.5 - (size - r));
      const dy = Math.max(r - y - 0.5, 0, y + 0.5 - (size - r));
      const dist = Math.hypot(dx, dy);
      const alpha = Math.max(0, Math.min(1, r - dist + 0.5));
      if (!alpha) continue;
      const t = (x + y) / (2 * size);
      let c = from.map((f, i) => f + (to[i] - f) * t);
      const px = x + 0.5, py = y + 0.5;
      const inside = edge(ax, ay, bx, by, px, py) <= 0 && edge(bx, by, cx, cy, px, py) <= 0 && edge(cx, cy, ax, ay, px, py) <= 0;
      if (inside) c = [255, 255, 255];
      const o = (y * size + x) * 4;
      // BGRA, premultiplied
      buf[o] = c[2] * alpha;
      buf[o + 1] = c[1] * alpha;
      buf[o + 2] = c[0] * alpha;
      buf[o + 3] = 255 * alpha;
    }
  }
  const img = nativeImage.createFromBitmap(buf, { width: size, height: size });
  cache.set(size, img);
  return img;
}

module.exports = { appIcon };
