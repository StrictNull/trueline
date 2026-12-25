// Writes tailwind-classes.json, which tells `unknown-token` what Tailwind has without a project's
// own theme. Run again after a new Tailwind release: node tailwind.mjs <folder of tailwindcss>
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const folder = resolve(process.argv[2]);
const { __unstable__loadDesignSystem: load } = await import(join(folder, "dist/lib.mjs"));
const theme = readFileSync(join(folder, "theme.css"), "utf8");
const utilities = "@tailwind utilities;";

const spaces = [
  "--color-", "--font-weight-", "--font-", "--text-", "--tracking-", "--leading-", "--spacing-", "--container-", "--radius-",
  "--border-width-", "--outline-width-", "--shadow-", "--inset-shadow-", "--drop-shadow-", "--text-shadow-", "--opacity-",
  "--blur-", "--transition-duration-", "--ease-", "--z-index-", "--transition-property-", "--stroke-width-", "--ring-width-",
  "--breakpoint-", "--width-", "--height-", "--max-width-", "--min-width-", "--max-height-", "--min-height-", "--size-", "--margin-", "--padding-", "--gap-",
  "--space-", "--inset-", "--translate-", "--flex-basis-", "--border-spacing-", "--text-indent-", "--scroll-margin-", "--scroll-padding-",
];
// Spaces that Trueline has names in. Other classes are not checked.
const ours = [
  "--color-", "--font-weight-", "--font-", "--text-", "--tracking-", "--spacing-", "--container-", "--radius-", "--border-width-",
  "--outline-width-", "--shadow-", "--opacity-", "--blur-", "--transition-duration-", "--ease-", "--z-index-", "--breakpoint-",
  "--transition-property-",
];

const full = await load(theme + utilities);
const roots = [...full.utilities.keys("functional")].filter((r) => /^[a-z]/.test(r));
const known = (system, names) => system.candidatesToCss(names).map((css) => css !== null);

const prefixes = Object.fromEntries(roots.map((r) => [r, { themes: [], bare: [] }]));
for (const space of spaces) {
  const system = await load(`@theme { ${space}zzz: 1px; }${utilities}`);
  known(system, roots.map((r) => `${r}-zzz`)).forEach((yes, i) => yes && prefixes[roots[i]].themes.push(space));
}
for (const [kind, value] of [["integer", "13"], ["quarter", "3.25"], ["fraction", "3/7"], ["percent", "75%"]]) {
  known(full, roots.map((r) => `${r}-${value}`)).forEach((yes, i) => yes && prefixes[roots[i]].bare.push(kind));
}
const main = roots.filter((r) => prefixes[r].themes.some((t) => ours.includes(t)));
// `font-stretch-50%` starts like `font-sans`, so its prefix has to be known as well.
for (const r of roots) if (!main.some((m) => r === m || r.startsWith(`${m}-`))) delete prefixes[r];

const bare = await load(utilities);
const starts = Object.keys(prefixes).map((r) => `${r}-`);
const number = /-(\d[\d.]*%?|\d+\/\d+)$/;
// `rounded-t` works on its own.
const works = known(full, roots);
const alone = roots.filter((_, i) => works[i]);
const all = [...bare.getClassList().map(([name]) => name), ...full.utilities.keys("static"), ...alone];
const names = all.filter((n) => starts.some((s) => n.startsWith(s)) && !number.test(n));
// Classes that look like any other word, such as `flex`. They tell a list of classes from a sentence.
const words = all.filter((n) => /^[a-z]+$/.test(n));

const defaults = {};
for (const [, name] of theme.matchAll(/^\s*(--[a-z0-9-]+):/gm)) {
  const space = [...spaces].sort((a, b) => b.length - a.length).find((s) => name.startsWith(s));
  if (space && !name.slice(2).includes("--")) (defaults[space] ??= []).push(name.slice(space.length));
}
// The colours are in tailwind-palette.json.
defaults["--color-"] = defaults["--color-"].filter((n) => !n.includes("-"));

const version = JSON.parse(readFileSync(join(folder, "package.json"), "utf8")).version;
const list = (entries) => entries.map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(",\n");
writeFileSync(
  join(import.meta.dirname, "tailwind-classes.json"),
  `{\n  "version": "${version}",\n  "prefixes": {\n${list(Object.entries(prefixes))}\n  },\n  "defaults": {\n${list(Object.entries(defaults))}\n  },\n  "names": ${JSON.stringify([...new Set(names)].sort())},\n  "words": ${JSON.stringify([...new Set(words)].sort())}\n}\n`,
);
