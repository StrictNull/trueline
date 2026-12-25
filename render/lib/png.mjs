// Reads the screenshots Chromium makes: 8 bits per channel, no interlacing.
import { inflateSync } from "node:zlib";

export function decode(file) {
  const width = file.readUInt32BE(16);
  const height = file.readUInt32BE(20);
  const channels = file[25] === 6 ? 4 : 3;
  const chunks = [];
  for (let at = 8; at < file.length; at += file.readUInt32BE(at) + 12) {
    if (file.toString("latin1", at + 4, at + 8) === "IDAT") chunks.push(file.subarray(at + 8, at + 8 + file.readUInt32BE(at)));
  }
  const raw = inflateSync(Buffer.concat(chunks));
  const row = width * channels;
  const data = Buffer.alloc(row * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (row + 1)];
    for (let x = 0; x < row; x++) {
      const at = y * row + x;
      const left = x >= channels ? data[at - channels] : 0;
      const up = y ? data[at - row] : 0;
      const corner = y && x >= channels ? data[at - row - channels] : 0;
      data[at] = raw[y * (row + 1) + 1 + x] + [0, left, up, (left + up) >> 1, paeth(left, up, corner)][filter];
    }
  }
  return { width, height, at: (x, y) => data.subarray((y * width + x) * channels, (y * width + x) * channels + 3) };
}

function paeth(a, b, c) {
  const [pa, pb, pc] = [Math.abs(b - c), Math.abs(a - c), Math.abs(a + b - 2 * c)];
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

const linear = Float64Array.from({ length: 256 }, (_, n) => (n / 255 <= 0.04045 ? n / 255 / 12.92 : ((n / 255 + 0.055) / 1.055) ** 2.4));
const light = (p) => 0.2126 * linear[p[0]] + 0.7152 * linear[p[1]] + 0.0722 * linear[p[2]];
export const ratio = (a, b) => {
  const [x, y] = [light(a), light(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};

/**
 * What a screenshot after focus shows that the one before did not.
 * `thick` counts the squares of 2 by 2 pixels in what stands out at 3:1 or more, so a line of 1 px gives none.
 * `faint` counts the same for what stands out less.
 */
export function difference(before, after) {
  const { width, height } = before;
  if (after.width !== width || after.height !== height) return { changed: Number.POSITIVE_INFINITY, clear: 0, thick: 0, faint: 0, best: 0 };
  // 0 is the same as before, 1 is faint, 2 stands out.
  const marks = new Uint8Array(width * height);
  const moved = new Uint16Array(width * height);
  const all = [];
  let clear = 0;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const [a, b] = [before.at(x, y), after.at(x, y)];
      const far = Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]);
      if (far < 6) continue;
      moved[y * width + x] = far;
      const r = ratio(a, b);
      all.push([r, a, b]);
      marks[y * width + x] = r >= 3 ? 2 : 1;
      if (r >= 3) clear++;
    }
  }
  // Smoothing leaves few whole pixels in a ring around something small and round, so parts of pixels count too.
  const squares = (mark, fits) => {
    const own = moved.filter((_, i) => marks[i] === mark).sort();
    const whole = own[Math.floor(own.length * 0.8)];
    let n = 0;
    for (let i = width + 1; own.length && i < marks.length; i++) {
      const four = [i, i - 1, i - width, i - width - 1];
      if (!(i % width) || four.some((p) => !marks[p])) continue;
      if (four.reduce((sum, p) => sum + Math.min(1, moved[p] / whole), 0) >= 3 && fits(i, four)) n++;
    }
    return n;
  };
  const thick = squares(2, (_, four) => four.filter((p) => marks[p] === 2).length >= 2);
  // The soft edge of something that stands out is faint too, and says nothing about its colour.
  const near = [-2, -1, 0, 1].flatMap((down) => [-2, -1, 0, 1].map((right) => down * width + right));
  const faint = squares(1, (i) => near.every((step) => marks[i + step] !== 2));
  all.sort((a, b) => a[0] - b[0]);
  const at = (list) => list[Math.floor(list.length * 0.8)] ?? [1];
  // Most of the mark has this contrast. The strongest pixel can be an accident of smoothing.
  const [best] = at(all);
  // The colours of a ring that is too faint. A line next to it can stand out, such as the edge of a card.
  const [ring, was, is] = at(all.filter(([r]) => r < 3));
  return { changed: all.length, clear, thick, faint, best, ...(was && { ring, colors: [hex(is), hex(was)] }) };
}

const hex = (c) => `#${[...c].map((n) => Math.round(n).toString(16).padStart(2, "0")).join("")}`;

/** Whether a colour is really there, within what rounding can change. */
export function shows(image, [r, g, b], share) {
  let n = 0;
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      const p = image.at(x, y);
      if (Math.abs(p[0] - r) <= 3 && Math.abs(p[1] - g) <= 3 && Math.abs(p[2] - b) <= 3) n++;
    }
  }
  return n >= share * image.width * image.height;
}

/** Contrast of a colour with everything behind it: the weakest part that is more than an accident, and the middle. */
export function against(image, ink, opacity) {
  const all = [];
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      const p = image.at(x, y);
      all.push([ratio([0, 1, 2].map((i) => Math.round(ink[i] * opacity + p[i] * (1 - opacity))), p), p]);
    }
  }
  all.sort((a, b) => a[0] - b[0]);
  const [middle, on] = all[Math.floor(all.length / 2)];
  return { weakest: all[Math.floor(all.length / 10)][0], middle, ink: hex(ink.map((n, i) => n * opacity + on[i] * (1 - opacity))), on: hex(on) };
}
