// Writes the six presets as CSS that can be put on any part of a page: `bun build/looks.ts`
import { readFileSync, writeFileSync } from "node:fs";
import { loadEngine } from "../src/lib/engine/engine.ts";

const at = (path: string) => new URL(`../${path}`, import.meta.url);

type Block = { media?: string; places: string[]; vars: Map<string, string> };

/** `.dark, .light:where(.a, .b)` is two. A list alone in `:where()` is a list too. */
function each(list: string): string[] {
  const all = list.split(/, (?![^(]*\))/);
  return all.flatMap((s) => (/^:where\([^()]*\)$/.test(s) ? each(s.slice(7, -1)) : [s]));
}

/** The blocks with variables: `@theme static`, `:root` and the modes. */
function read(css: string): Block[] {
  const blocks: Block[] = [];
  const pattern = /(?:^|\n)(@media[^{]+\{\n\s+)?(@theme static|[:.[][^{}]*?) \{\n([^{}]*)\}/g;
  for (const [, media, places, body] of css.matchAll(pattern)) {
    const vars = [...body!.matchAll(/(--[\w-]+): ([^;]+);/g)].map((m) => [m[1]!, m[2]!] as const);
    blocks.push({ media: media?.replace(/\s*\{\s*$/, ""), places: places === "@theme static" ? [":root"] : each(places!), vars: new Map(vars) });
  }
  return blocks;
}

/** Where a mode applies: on the look itself, inside it, or around it. All equally specific, so the last one wins. */
function place(selector: string, look: string) {
  // A part of the page with a look of its own keeps that one.
  const own = ":where(:not([data-look]))";
  // Light and dark again, or the values of the website itself would come through there.
  if (selector === ":root") return [`${look}[data-look]`, `${look} .light${own}`, `${look} .dark${own}`];
  // `.dark:where([data-contrast="more"] *)` is a dark part inside more contrast.
  const [, part, outer, not = ""] = /^(.+?):where\(([^()]+) \*\)(.*)$/.exec(selector) ?? [];
  const mode = outer ? `:where(${outer})` : selector;
  const inside = outer ? ` ${part}${not}` : "";
  const places = [`${look}${mode}${inside}`, `${look} ${mode}${inside}${own}`];
  return mode === ".light" ? places : [...places, `${mode} ${look}${inside}`];
}

/** The page behind a strip can wear any look, so a variable is left out only if it is the same everywhere, in every mode. */
function fixed(all: Block[][]) {
  const seen = new Map<string, Set<string>>();
  for (const block of all.flat()) {
    const mode = block.media || block.places[0] !== ":root";
    for (const [name, value] of block.vars) {
      const values = seen.get(name) ?? new Set();
      seen.set(name, values.add(mode || value.includes("var(") ? `${value} (changes)` : value));
    }
  }
  return new Set([...seen].filter(([, values]) => values.size === 1 && ![...values][0]!.endsWith("(changes)")).map(([name]) => name));
}

/** So that no two neighbours have the same background. */
const ORDER = ["ledger", "poster", "pebble", "gazette", "console", "civic"];

const engine = await loadEngine();
const presets = engine.presets().toSorted((a, b) => ORDER.indexOf(a.name) - ORDER.indexOf(b.name));
const sheets = presets.map(({ code }) => read(engine.build(code).css));
const same = fixed([read(readFileSync(at("src/styles/trueline.css"), "utf8")), ...sheets]);

let css = "/* Written by build/looks.ts from Trueline's own presets. */\n";
const looks = presets.map(({ name, title, description, code, recipe }, i) => {
  for (const { media, places, vars } of sheets[i]!) {
    const lines = [...vars].filter(([n]) => !same.has(n) && !/^--(breakpoint|container)/.test(n)).map(([n, v]) => `  ${n}: ${v};`);
    if (lines.length === 0) continue;
    const selector = places.flatMap((p) => place(p, `[data-look="${name}"]`)).join(",\n");
    css += media ? `${media} {\n${selector} {\n${lines.join("\n")}\n}\n}\n` : `${selector} {\n${lines.join("\n")}\n}\n`;
  }
  const fonts = [...new Set([recipe.type.text, recipe.type.heading, recipe.type.code])].filter((f) => f !== null);
  return { name, title, description, code, fonts };
});
writeFileSync(at("src/styles/looks.css"), css);
writeFileSync(at("src/data/looks.json"), `${JSON.stringify(looks, null, 2)}\n`);
console.log(looks.length, "looks,", css.length, "bytes");
