// A mode can be switched on for the page, for a part of it or by the system of the person who reads. Wherever that happens, a
// variable has to be what the tokens say for the switches nearest to an element. Random designs, and a browser says what it shows.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { chromium } from "playwright";

const run = promisify(execFile);
const root = fileURLToPath(new URL("../..", import.meta.url));
const program = process.env.TRUELINE_PROGRAM ?? path.join(root, "target/debug/trueline");
/** What each choice is when nothing is switched on, and what else it can be. */
const CHOICES = { theme: ["light", "dark"], brand: ["main", "festival"], contrast: ["standard", "more"], density: ["comfortable", "compact"] };
const ORDERS = [["theme", "brand", "contrast"], ["theme", "brand", "contrast", "density"], ["brand", "theme", "contrast"], ["theme", "contrast", "brand"], ["theme", "density", "brand", "contrast"]];
/** What switches a theme on. The first is what Trueline does, and the others are found in apps. */
const SWITCHES = [
  null,
  { dark: "@media (prefers-color-scheme: dark)" },
  { dark: ["@media (prefers-color-scheme: dark) { :root:not(.light) }", ".dark"] },
  { dark: ':root[data-theme="dark"]', light: ':root[data-theme="light"]' },
];

/** The same numbers every time, from 0 up to 1. */
function numbers(seed) {
  let n = seed;
  return () => {
    n = (n + 0x6d2b79f5) | 0;
    let t = Math.imul(n ^ (n >>> 15), 1 | n);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

/** A small design: a few colours, some of them the same as another one, and modes that change some. `null` when Trueline refuses it. */
async function design(folder, seed) {
  const random = numbers(seed);
  const order = ORDERS[seed % ORDERS.length];
  const theme = Math.floor(seed / ORDERS.length) % SWITCHES.length;
  const names = Array.from({ length: 2 + Math.floor(random() * 5) }, (_, i) => `c${i}`);
  // With a few greys, two names often have the same colour, and a mode can point one of them to the other.
  const few = seed % 2 === 1;
  const channels = () => (few ? Array(3).fill(Math.floor(random() * 6) / 5) : [random(), random(), random()].map((n) => Math.round(n * 100) / 100));
  const color = () => ({ colorSpace: "srgb", components: channels() });
  const value = (i) => (i && random() < 0.4 ? `{color.${names[Math.floor(random() * i)]}}` : color());
  const tokens = (share) => Object.fromEntries(names.flatMap((name, i) => (random() < share ? [[name, { $value: value(i) }]] : [])));
  const file = (color) => ({ color: { $type: "color", ...color } });
  const usual = tokens(1);
  const files = { "tokens/usual.json": file(usual) };
  const modifiers = {};
  for (const name of order) {
    const [off, on] = CHOICES[name];
    const own = tokens(0.5);
    // Now and then a mode asks for the usual value.
    for (const key of Object.keys(own)) if (random() < 0.15) own[key] = usual[key];
    files[`tokens/${on}.json`] = file(own);
    modifiers[name] = { contexts: { [off]: [], [on]: [{ $ref: `tokens/${on}.json` }] }, default: off };
  }
  if (SWITCHES[theme]) modifiers.theme.$extensions = { "dev.strictnull.trueline": { selectors: SWITCHES[theme] } };
  files["trueline.json"] = { name: "random", targets: [] };
  files["tokens.resolver.json"] = {
    version: "2025-10-01",
    sets: { usual: { sources: [{ $ref: "tokens/usual.json" }] } },
    modifiers,
    resolutionOrder: [{ $ref: "#/sets/usual" }, ...order.map((name) => ({ $ref: `#/modifiers/${name}` }))],
  };
  const app = path.join(folder, String(seed));
  await fs.mkdir(path.join(app, "design/tokens"), { recursive: true });
  await Promise.all([["package.json", {}], ...Object.entries(files).map(([name, doc]) => [`design/${name}`, doc])]
    .map(([name, doc]) => fs.writeFile(path.join(app, name), JSON.stringify(doc))));
  const read = async (what) => (await run(program, ["export", what], { cwd: app, maxBuffer: 1e8 })).stdout;
  let css;
  try {
    css = await read("css");
  } catch (error) {
    if (/the tokens have a problem/.test(error.stderr)) return null;
    throw error;
  }
  const all = {};
  for (const { mode, tokens } of JSON.parse(await read("json")).modes) {
    all[order.map((name) => mode[name]).join(" ")] = Object.fromEntries(Object.values(tokens).map((t) => [t.css, t.value.hex]));
  }
  return { seed, order, theme, css, all };
}

/** Runs in the page: every way to put the modes on one, two or three elements inside each other. */
function wrong({ order, theme, css, all, CHOICES, system }) {
  document.querySelector("style").textContent = css;
  const page = document.documentElement;
  const canvas = document.createElement("canvas").getContext("2d");
  const hex = (text) => {
    canvas.fillStyle = "#010203";
    canvas.fillStyle = text;
    return canvas.fillStyle;
  };
  const put = (element, on) => {
    for (const { name } of [...element.attributes]) element.removeAttribute(name);
    for (const [name, value] of on) name === "theme" && theme !== 3 ? element.classList.add(value) : element.setAttribute(`data-${name}`, value);
  };
  // Dark, and light again. The other modes only have a way there. Where dark follows the system, no class switches it on.
  const switches = order.flatMap((name) => (name !== "theme" ? [[name, CHOICES[name][1]]] : theme === 1 ? [[name, "light"]] : [[name, "dark"], [name, "light"]]));
  let sets = [[]];
  for (const one of switches) sets = [...sets, ...sets.filter((set) => !set.some(([name]) => name === one[0])).map((set) => [...set, one])];
  const ones = sets.filter((set) => set.length === 1);
  const chains = [...sets.map((a) => [a]), ...sets.flatMap((a) => sets.filter((b) => b.length === 1 || b.length === 2).map((b) => [a, b])), ...ones.flatMap((a) => ones.flatMap((b) => ones.map((c) => [a, b, c])))];
  const isTheme = (set) => set.some(([name]) => name === "theme");
  let count = 0;
  const found = [];
  for (const chain of chains) {
    // A switch with `:root` is for the page, and where dark follows the system alone, `.light` is for a part of the page.
    if ((theme === 3 && chain.slice(1).some(isTheme)) || (theme === 1 && system.dark && isTheme(chain[0]))) continue;
    const now = Object.fromEntries(order.map((name) => [name, CHOICES[name][0]]));
    if (system.dark) now.theme = "dark";
    if (system.more) now.contrast = "more";
    document.body.replaceChildren();
    let element = page;
    chain.forEach((on, i) => {
      if (i) element = (element === page ? document.body : element).appendChild(document.createElement("div"));
      put(element, on);
      Object.assign(now, Object.fromEntries(on));
    });
    const [want, style] = [all[order.map((name) => now[name]).join(" ")], getComputedStyle(element)];
    count++;
    for (const [name, value] of Object.entries(want)) {
      const shown = hex(style.getPropertyValue(name));
      if (shown !== value) found.push(`${JSON.stringify(system)} ${chain.map((on) => on.map((s) => s.join("=")).join(" ") || "nothing").join(" > ")}: ${name} is ${shown} and not ${value}`);
    }
  }
  return { count, found };
}

test("a mode is right on the page, in a part of it and from the system", async () => {
  if (!process.env.TRUELINE_PROGRAM) await run("cargo", ["build", "--quiet", "--bin", "trueline"], { cwd: root });
  const folder = await fs.mkdtemp(path.join(os.tmpdir(), "trueline-modes-"));
  const browser = await chromium.launch();
  try {
    const designs = [];
    for (let first = 0; first < 320; first += 8) designs.push(...(await Promise.all(Array.from({ length: 8 }, (_, i) => design(folder, first + i)))));
    const good = designs.filter(Boolean);
    assert.ok(good.length > 200, `${good.length} designs`);
    let count = 0;
    for (const system of [{}, { more: true }, { dark: true }, { more: true, dark: true }]) {
      const page = await browser.newPage({ contrast: system.more ? "more" : "no-preference", colorScheme: system.dark ? "dark" : "light" });
      await page.setContent("<!doctype html><html><head><style></style></head><body></body></html>");
      for (const one of good.filter((d) => !system.dark || d.theme === 1 || d.theme === 2)) {
        const result = await page.evaluate(wrong, { ...one, CHOICES, system });
        assert.deepEqual(result.found.slice(0, 5), [], `design ${one.seed}, ${one.order.join(", ")}\n${one.css}`);
        count += result.count;
      }
      await page.close();
    }
    assert.ok(count > 100_000, `${count} looked at`);
  } finally {
    await browser.close();
    await fs.rm(folder, { recursive: true, force: true });
  }
});
