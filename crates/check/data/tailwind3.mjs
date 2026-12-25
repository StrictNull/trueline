// Writes tailwind3-classes.json, which tells `unknown-token` what Tailwind 3 has, and what came with Tailwind 4. And
// tailwind3-palette.json, because its colours have other values than those of Tailwind 4.
// Run again after a new Tailwind release: node tailwind3.mjs <folder of tailwindcss 3> <folder of tailwindcss 4>
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";

const [folder, four] = process.argv.slice(2).map((path) => resolve(path));
const require = createRequire(join(folder, "package.json"));
const { default: resolveConfig } = await import(join(folder, "resolveConfig.js"));
const { createContext } = require(join(folder, "lib/lib/setupContextUtils.js"));
const { generateRules } = require(join(folder, "lib/lib/generateRules.js"));
const { __unstable__loadDesignSystem: load } = await import(join(four, "dist/lib.mjs"));

const read = (theme) => resolveConfig({ content: [], theme });
const classes = (theme) => createContext(read(theme)).getClassList().filter((name) => typeof name === "string");
const groups = Object.keys(read({}).theme);
const empty = Object.fromEntries(groups.map((g) => [g, {}]));

// Groups that Trueline has names in. Of classes that take their name from none of them, such as `rotate-7`, only numbers are
// checked, because the rest can be a word of someone's own, as in `order-list`.
const ours = [
  "colors", "fontFamily", "fontWeight", "fontSize", "letterSpacing", "spacing", "maxWidth", "borderRadius", "borderWidth", "outlineWidth",
  "boxShadow", "opacity", "blur", "transitionDuration", "transitionTimingFunction", "zIndex", "screens",
];

/** The start of every class that takes a name from a group, also through another one: `spacing` gives `p`, `w` and `gap`. */
const starts = (group) => {
  const value = group === "colors" ? "#123456" : "1px";
  return classes({ extend: { [group]: { zzz: value } } })
    .filter((name) => name.endsWith("-zzz") && !name.startsWith("-"))
    .map((name) => name.slice(0, -4));
};

const prefixes = {};
for (const group of groups) for (const start of starts(group)) (prefixes[start] ??= []).push(group);
const main = Object.keys(prefixes).filter((p) => prefixes[p].some((g) => ours.includes(g)));
const bare = (p) => (main.some((m) => p === m || p.startsWith(`${m}-`)) ? [] : ["number"]);

/** The names in a group, without those that it takes from another one. Colours can be groups themselves. */
const names = (all, start = "") =>
  Object.entries(all).flatMap(([name, value]) => {
    const full = name === "DEFAULT" ? start.slice(0, -1) : start + name;
    return value && typeof value === "object" && !Array.isArray(value) ? names(value, `${full}-`) : full ? [full] : [];
  });
const defaults = {};
for (const group of new Set(Object.values(prefixes).flat())) {
  const { [group]: _, ...others } = empty;
  const own = names(read(others).theme[group] ?? {});
  if (own.length) defaults[group] = own;
}

// What is left when the theme has nothing in it, such as `text-center`. `rounded` and `border` stand for the usual name of a group.
const alone = groups.flatMap((g) => classes({ ...empty, [g]: { DEFAULT: "1px" } }));
const start = (name) => Object.keys(prefixes).some((p) => name.startsWith(`${p}-`));
const whole = [...new Set([...classes(empty), ...alone])].filter((name) => start(name) && !name.startsWith("-"));

// Tailwind 3 warns about classes that can mean two things.
console.warn = () => {};
const usual = createContext(read({}));
const makes = (name) => generateRules(new Set([name]), usual).length > 0;
const system = await load(readFileSync(join(four, "index.css"), "utf8"), { base: four });
const suggested = [...system.getClassList().map(([name]) => name), ...usual.getClassList().filter((name) => typeof name === "string")];
const newer = (kind) => [...system.utilities.keys(kind)].filter((name) => /^[a-z]/.test(name) && !makes(name)).sort();
const isNew = (start) => ![...["1", "1px", "red"].map((value) => `${start}-[${value}]`), ...suggested.filter((name) => name.startsWith(`${start}-`))].some(makes);
const later = { names: newer("static"), starts: newer("functional").filter(isNew) };

// These are old names for some of the others, and reading one of them prints a warning.
const old = ["lightBlue", "warmGray", "trueGray", "coolGray", "blueGray"];
const colors = require(join(folder, "colors.js"));
const shades = Object.keys(colors).filter((hue) => !old.includes(hue) && typeof colors[hue] === "object");
const palette = shades.flatMap((hue) => Object.entries(colors[hue]).map(([shade, value]) => [`${hue}-${shade}`, value]));
palette.push(...["black", "white"].map((name) => [name, colors[name]]));
writeFileSync(join(import.meta.dirname, "tailwind3-palette.json"), `${JSON.stringify(Object.fromEntries(palette), null, 1)}\n`);

const version = JSON.parse(readFileSync(join(folder, "package.json"), "utf8")).version;
const list = (entries) => entries.map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(",\n");
writeFileSync(
  join(import.meta.dirname, "tailwind3-classes.json"),
  `{\n  "version": "${version}",\n  "prefixes": {\n${list(Object.entries(prefixes).map(([p, themes]) => [p, { themes, bare: bare(p) }]))}\n  },\n  "defaults": {\n${list(Object.entries(defaults))}\n  },\n  "names": ${JSON.stringify(whole.sort())},\n  "newer": ${JSON.stringify(later)}\n}\n`,
);
