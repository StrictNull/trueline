/** Lightness 0 to 1, colour strength (chroma) 0 to about 0.32, hue 0 to 360. */
export type Lch = { l: number; c: number; h: number };

/** The most strength any sRGB colour has, so the width of the picker. */
export const STRONGEST = 0.325;

/** Linear sRGB without clipping: below 0 or above 1 means that screens cannot show it. */
function linear({ l, c, h }: Lch): [number, number, number] {
  const a = c * Math.cos((h * Math.PI) / 180);
  const b = c * Math.sin((h * Math.PI) / 180);
  const x = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const y = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const z = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
    -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
    -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
  ];
}

const fits = (color: Lch) => linear(color).every((v) => v >= -1e-6 && v <= 1 + 1e-6);

/** The strongest colour a screen can show at this lightness and hue. */
export function strongest(l: number, h: number) {
  let [inside, outside] = [0, 0.4];
  for (let i = 0; i < 14; i++) {
    const c = (inside + outside) / 2;
    if (fits({ l, c, h })) inside = c;
    else outside = c;
  }
  return inside;
}

/** As it is written in a recipe: short numbers, and always a colour that screens can show. */
export function write({ l, c, h }: Lch) {
  const strength = Math.floor(Math.min(c, strongest(l, h)) * 1000) / 1000;
  return `oklch(${+l.toFixed(3)} ${strength} ${+h.toFixed(1)})`;
}

/** The browser knows every way to write a colour, so it does the reading. */
function inBrowser(css: string) {
  const probe = document.createElement("i");
  probe.style.color = `oklch(from ${css} l c h)`;
  document.body.append(probe);
  const { color } = getComputedStyle(probe);
  probe.remove();
  return color;
}

/** A colour that the engine has no word for, such as `tomato`, in one that it has. */
export function translate(css: string) {
  if (!CSS.supports("color", css)) return;
  // A slash is how the browser writes transparency.
  return inBrowser(css).includes("/") ? undefined : write(read(css));
}

export function read(css: string): Lch {
  const text = /^oklch\([\d. ]+\)$/.test(css) || typeof document === "undefined" ? css : inBrowser(css);
  const [l = 0.5, c = 0, h = 0] = (text.match(/-?[\d.]+(e-\d+)?|none/g) ?? []).map((part) => Number(part) || 0);
  return { l, c, h };
}

const GAMMA = Uint8ClampedArray.from({ length: 1025 }, (_, i) => {
  const v = i / 1024;
  return 255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
});

/** Paints every colour a screen can show at this hue: strength from left to right, lightness from bottom to top. */
export function paint(canvas: HTMLCanvasElement, h: number) {
  const context = canvas.getContext("2d")!;
  const { width, height } = canvas;
  const image = context.createImageData(width, height);
  for (let y = 0; y < height; y++) {
    const l = 1 - y / (height - 1);
    const edge = (strongest(l, h) / STRONGEST) * (width - 1);
    for (let x = 0; x <= Math.min(edge + 1, width - 1); x++) {
      const rgb = linear({ l, c: (Math.min(x, edge) / (width - 1)) * STRONGEST, h });
      const at = (y * width + x) * 4;
      for (let i = 0; i < 3; i++) image.data[at + i] = GAMMA[Math.round(Math.min(1, Math.max(0, rgb[i]!)) * 1024)]!;
      // The last pixel is only partly inside, which keeps the edge smooth.
      image.data[at + 3] = 255 * Math.min(1, edge + 1 - x);
    }
  }
  context.putImageData(image, 0, 0);
}
