// `trueline init` may not change how an app looks. Every folder in fixtures/looks is one way to write a theme. The real
// Tailwind builds it before and after, and a browser says how every element looks.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { compile, optimize } from "@tailwindcss/node";
import { Scanner } from "@tailwindcss/oxide";
import { chromium } from "playwright";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

const root = fileURLToPath(new URL("../..", import.meta.url));
const looks = path.join(root, "fixtures/looks");
const run = promisify(execFile);
const PACKAGE = { name: "demo", private: true, type: "module", dependencies: { react: "^19.0.0", "react-dom": "^19.0.0", tailwindcss: "^4.1.0" } };
/** The page as it is, and with the class that most themes use. An app with something else to show has a states.json. */
const USUAL = [{ name: "light" }, { name: "dark", html: 'class="dark"' }];
/** Stylesheets that come with a package, as small as they can be. */
const PACKAGES = {
  "tw-animate-css": "@utility animate-in { animation: enter 150ms ease; }\n@keyframes enter { from { opacity: 0; } }\n",
  shadcn: "@custom-variant data-open (&:where([data-state=\"open\"], [data-open]));\n@theme inline { --animate-accordion-down: accordion-down 0.2s ease-out; }\n@keyframes accordion-down { from { height: 0; } }\n",
};

/** What @tailwindcss/vite does, without Vite. */
async function css(app) {
  const entry = path.join(app, "src/index.css");
  const compiler = await compile(await fs.readFile(entry, "utf8"), { base: path.dirname(entry), from: entry, onDependency() {} });
  const own = compiler.root === "none" ? [] : [{ ...(compiler.root ?? { base: app, pattern: "**/*" }), negated: false }];
  const { code } = optimize(compiler.build(new Scanner({ sources: [...own, ...compiler.sources] }).scan()));
  const more = await fs.readFile(path.join(app, "src/App.css"), "utf8").catch(() => "");
  return `${code}\n${more}`;
}

/** Runs in the page: every element with all that the browser worked out for it. */
function seen() {
  for (const animation of document.getAnimations()) {
    animation.pause();
    animation.currentTime = 0;
  }
  // A corner of 9999px and one of infinity are both as round as can be.
  const value = (text) => (/^(3\.35544e\+07px|9999px)$/.test(text) ? "round" : text);
  const styles = (element, part) => {
    const computed = getComputedStyle(element, part);
    return Object.fromEntries([...computed].filter((name) => !name.startsWith("--")).map((name) => [name, value(computed.getPropertyValue(name))]));
  };
  return [document.documentElement, document.body, ...document.body.querySelectorAll("*")].map((element) => ({
    what: `<${element.tagName.toLowerCase()}> ${element.getAttribute("class") ?? ""}`.trim(),
    parts: {
      "": styles(element),
      "::before": getComputedStyle(element, "::before").content === "none" ? {} : styles(element, "::before"),
      "::placeholder": "placeholder" in element ? styles(element, "::placeholder") : {},
    },
  }));
}

function differences(then, now) {
  assert.equal(now.length, then.length);
  return then.flatMap(({ what, parts }, i) =>
    Object.entries(parts).flatMap(([part, all]) =>
      Object.keys(all).filter((name) => all[name] !== now[i].parts[part][name]).map((name) => `${what}${part} ${name}: ${all[name]} -> ${now[i].parts[part][name]}`),
    ),
  );
}

describe("init changes nothing on screen", { concurrency: 4 }, async () => {
  const names = (await fs.readdir(looks, { withFileTypes: true })).filter((f) => f.isDirectory()).map((f) => f.name);
  const program = process.env.TRUELINE_PROGRAM ?? path.join(root, "target/debug/trueline");
  let work, browser, vite;

  before(async () => {
    if (!process.env.TRUELINE_PROGRAM) await run("cargo", ["build", "--quiet", "--bin", "trueline"], { cwd: root });
    work = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), "trueline-looks-")));
    // As in a repository with several apps, so nothing above it is read.
    await fs.mkdir(path.join(work, ".git"));
    const modules = path.join(work, "node_modules");
    await fs.mkdir(modules);
    for (const name of ["react", "react-dom", "tailwindcss"]) await fs.symlink(path.join(root, "render/node_modules", name), path.join(modules, name));
    for (const [name, text] of Object.entries(PACKAGES)) {
      await fs.mkdir(path.join(modules, name));
      await fs.writeFile(path.join(modules, name, "tailwind.css"), text);
      const exports = { ".": { style: "./tailwind.css" }, "./tailwind.css": { style: "./tailwind.css" } };
      await fs.writeFile(path.join(modules, name, "package.json"), JSON.stringify({ name, version: "1.0.0", exports }));
    }
    browser = await chromium.launch();
    vite = await createServer({
      root: work, configFile: false, appType: "custom", logLevel: "silent",
      server: { middlewareMode: true, hmr: false, watch: null, fs: { strict: false } }, optimizeDeps: { noDiscovery: true, include: [] },
    });
  });
  after(async () => {
    await vite?.close();
    await browser?.close();
    if (work) await fs.rm(work, { recursive: true, force: true });
  });

  for (const name of names) {
    test(name, async () => {
      const [old, fresh] = ["before", "after"].map((folder) => path.join(work, folder, name));
      for (const app of [old, fresh]) {
        await fs.cp(path.join(looks, name), app, { recursive: true });
        await fs.writeFile(path.join(app, "package.json"), JSON.stringify(PACKAGE));
      }
      await run(program, ["init"], { cwd: fresh });
      const code = await fs.readFile(path.join(old, "src/App.tsx"), "utf8");
      assert.equal(await fs.readFile(path.join(fresh, "src/App.tsx"), "utf8"), code, "init leaves the code alone");

      const { default: App } = await vite.ssrLoadModule(path.join(old, "src/App.tsx"));
      const markup = renderToStaticMarkup(createElement(App));
      const sheets = await Promise.all([old, fresh].map(css));
      const states = await fs.readFile(path.join(looks, name, "states.json"), "utf8").then(JSON.parse, () => USUAL);
      const page = await browser.newPage();
      const wrong = [];
      for (const { name, html = "", body = "", script = "", media = {}, width = 1280 } of states) {
        await page.setViewportSize({ width, height: 900 });
        await page.emulateMedia({
          media: media.type ?? "screen",
          colorScheme: media["prefers-color-scheme"] ?? "light", contrast: media["prefers-contrast"] ?? "no-preference",
          reducedMotion: media["prefers-reduced-motion"] ?? "no-preference",
        });
        const both = [];
        for (const sheet of sheets) {
          await page.setContent(`<!doctype html><html ${html}><head><meta charset="utf-8"><style>${sheet}</style></head><body ${body}>${markup}<script>${script}</script></body></html>`);
          both.push(await page.evaluate(seen));
        }
        wrong.push(...differences(...both).map((line) => `${name}: ${line}`));
      }
      await page.close();
      assert.deepEqual(wrong.slice(0, 8), [], `${wrong.length} differences`);
    });
  }
});
