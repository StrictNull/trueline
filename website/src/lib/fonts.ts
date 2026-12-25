type Css = { default: string };
export type FontUse = "text" | "heading" | "code";
export type Font = {
  /** As it is written in a recipe and in CSS. */
  name: string;
  /** What it is like, in a few words. */
  look: string;
  uses: FontUse[];
  /** Shown until the font has loaded. */
  fallback: string;
  load: () => Promise<Css>[];
};

const sans = "ui-sans-serif, system-ui, sans-serif";
const serif = "ui-serif, Georgia, serif";
const mono = "ui-monospace, SFMono-Regular, Menlo, monospace";

/** Few, and each for a different reason. All of them are free and open. */
export const FONTS: Font[] = [
  { name: "Inter", look: "Neutral, made for screens", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/inter/index.css?inline")] },
  { name: "Geist", look: "Exact and modern", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/geist/index.css?inline")] },
  { name: "Source Sans 3", look: "Quiet, good for long text", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/source-sans-3/index.css?inline")] },
  { name: "Atkinson Hyperlegible Next", look: "Every letter easy to tell apart", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/atkinson-hyperlegible-next/index.css?inline")] },
  { name: "Nunito", look: "Round and friendly", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/nunito/index.css?inline")] },
  { name: "Archivo", look: "Firm, with a newspaper past", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/archivo/index.css?inline")] },
  { name: "Space Grotesk", look: "Technical, with odd details", uses: ["text", "heading"], fallback: sans, load: () => [import("@fontsource-variable/space-grotesk/index.css?inline")] },
  { name: "Bricolage Grotesque", look: "Loud and a little uneven", uses: ["heading"], fallback: sans, load: () => [import("@fontsource-variable/bricolage-grotesque/index.css?inline")] },
  { name: "Unbounded", look: "Very wide and round", uses: ["heading"], fallback: sans, load: () => [import("@fontsource-variable/unbounded/index.css?inline")] },
  { name: "Oswald", look: "Narrow, fits long words", uses: ["heading"], fallback: sans, load: () => [import("@fontsource-variable/oswald/index.css?inline")] },
  { name: "Newsreader", look: "A serif for reading", uses: ["text", "heading"], fallback: serif, load: () => [import("@fontsource-variable/newsreader/index.css?inline")] },
  { name: "Bitter", look: "A sturdy slab serif", uses: ["text", "heading"], fallback: serif, load: () => [import("@fontsource-variable/bitter/index.css?inline")] },
  { name: "Fraunces", look: "Soft, old and warm", uses: ["heading"], fallback: serif, load: () => [import("@fontsource-variable/fraunces/index.css?inline")] },
  { name: "Playfair Display", look: "Elegant, thick and thin", uses: ["heading"], fallback: serif, load: () => [import("@fontsource-variable/playfair-display/index.css?inline")] },
  { name: "Geist Mono", look: "Clean and even", uses: ["heading", "code"], fallback: mono, load: () => [import("@fontsource-variable/geist-mono/index.css?inline")] },
  { name: "JetBrains Mono", look: "Tall letters, made for code", uses: ["heading", "code"], fallback: mono, load: () => [import("@fontsource-variable/jetbrains-mono/index.css?inline")] },
  { name: "Space Mono", look: "Typewriter from the future", uses: ["heading", "code"], fallback: mono, load: () => [import("@fontsource/space-mono/400.css?inline"), import("@fontsource/space-mono/700.css?inline")] },
];

export const fontFamily = (name: string) => `"${name}", ${FONTS.find((f) => f.name === name)?.fallback ?? sans}`;

const loaded = new Set<string>();

/** Makes a font from the list available under its own name. Browsers fetch the file when text first uses it. */
export async function loadFont(name: string) {
  const font = FONTS.find((f) => f.name === name);
  if (!font || loaded.has(name)) return;
  loaded.add(name);
  try {
    const parts = await Promise.all(font.load());
    const style = document.createElement("style");
    // Fontsource calls it "Inter Variable", but a recipe says "Inter".
    style.textContent = parts.map((p) => p.default.replaceAll(`${name} Variable`, name)).join("\n");
    document.head.append(style);
  } catch {
    // Offline. The fallback stays, and the next use tries again.
    loaded.delete(name);
  }
}
