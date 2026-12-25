// Turns the examples into one page, in memory. Nothing stays behind in the app's folder.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, extname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HARNESS = fileURLToPath(new URL("harness.js", import.meta.url));
/** These render whole sites or publish them, and would replace our page with the app's own. */
const FOREIGN = /tanstack|react-router|remix|cloudflare|nitro|sveltekit|astro|vike|vinxi|pwa|sentry|visualizer|compression|legacy|prerender|ssr/i;
/** These are there to build components. */
const BUILDERS =
  /^vite:react|tailwind|ts-?(config-)?paths|alias|svg|mdx|styled|emotion|vanilla-extract|linaria|wyw|stylex|unocss|pigment|griffel|compiled|icons|auto-import|babel|swc|oxc|macro|lingui|relay|polyfill|imagetools|glsl|environment|commonjs/i;
/** What a plugin can do when a build starts or ends, whatever the build is for. */
const ACTS = ["config", "configEnvironment", "options", "buildStart", "buildApp", "buildEnd", "outputOptions", "renderStart", "renderError", "generateBundle", "writeBundle", "closeBundle"];
/** And with these it changes a file that somebody imports. */
const MODULES = ["resolveId", "resolveDynamicImport", "load", "transform"];
const SKIP = new Set(["node_modules", "dist", "build", "out", "coverage", "target", "public"]);

const from = (folder) => createRequire(join(folder, "package.json"));
const first = (folder, name) => ["ts", "mts", "js", "mjs", "cjs", "cts"].map((e) => join(folder, `${name}.${e}`)).find(existsSync);

export function find(module, folder) {
  try {
    return from(folder).resolve(module);
  } catch {
    return null;
  }
}

/** The stylesheet that loads Tailwind, nearest to the top of the app. */
export function stylesheet(app) {
  for (let folders = [app]; folders.length; ) {
    const next = [];
    for (const folder of folders) {
      for (const entry of readdirSync(folder, { withFileTypes: true })) {
        const path = join(folder, entry.name);
        if (entry.isDirectory()) {
          if (!SKIP.has(entry.name) && !entry.name.startsWith(".")) next.push(path);
        } else if (entry.name.endsWith(".css") && /@import\s+["']tailwindcss|@tailwind\s+base/.test(readFileSync(path, "utf8"))) return path;
      }
    }
    folders = next;
  }
  return null;
}

/**
 * Keeps the React plugin, Tailwind, aliases and the like. Any other plugin can do more than build a component when Vite starts or
 * ends, such as set up a database or upload files. `left` has the names of those.
 */
async function ours(plugins) {
  const all = (await Promise.all([plugins].flat(Infinity))).flat(Infinity).filter((p) => p && !FOREIGN.test(p.name ?? ""));
  const builds = (p) => BUILDERS.test(p.name ?? "") || (MODULES.some((hook) => p[hook]) && !ACTS.some((hook) => p[hook]));
  return { plugins: all.filter(builds), left: [...new Set(all.filter((p) => !builds(p)).map((p) => p.name ?? "one without a name"))] };
}

/** Nothing is written in the first way. It does not know `__dirname`, which many settings have, and Vite's usual way does. */
async function load(vite, file, app) {
  const by = (loader) => vite.loadConfigFromFile({ command: "build", mode: "development" }, file, app, "silent", undefined, loader);
  return (await by("runner").catch(() => by("bundle"))).config;
}

async function settings(app) {
  const own = find("vite", app);
  const other = own ?? find("vite", dirname(HARNESS));
  if (!other) throw new Error("The app has no Vite, and the render checks need it to show components. Run `npm install --save-dev vite @tailwindcss/vite`.");
  const vite = await import(pathToFileURL(other));
  const file = own && first(app, "vite.config");
  if (file) {
    const { root, resolve: aliases, css, define, plugins: all } = await load(vite, file, app);
    const { plugins, left } = await ours(all);
    return { vite, left, config: { root: resolve(app, root ?? "."), resolve: aliases, css, define, plugins } };
  }
  const postcss = first(app, "postcss.config") ?? [".postcssrc", ".postcssrc.json"].map((f) => join(app, f)).find(existsSync);
  const plugins = postcss ? [] : [(await import("@tailwindcss/vite")).default()];
  return { vite, left: [], config: { root: app, plugins } };
}

/** Components read the direction from their library, and from nothing else. */
function direction(app) {
  const base = find("@base-ui/react/direction-provider", app);
  if (base) return `import { DirectionProvider } from "@base-ui/react/direction-provider"; export { DirectionProvider as Direction };`;
  if (find("@radix-ui/react-direction", app)) return `import { DirectionProvider } from "@radix-ui/react-direction"; export { DirectionProvider as Direction };`;
  return `import { Fragment, createElement } from "react"; export const Direction = ({ children }) => createElement(Fragment, null, children);`;
}

/**
 * Gives the files of the page by address, and the components that could not be built.
 * `css` replaces the stylesheet that is looked up in the app.
 */
export async function build(app, components, css) {
  const { vite, left, config } = await settings(app);
  const styles = css ? resolve(app, css) : stylesheet(app);
  // These live in the app's folder by name only, so `react` is the app's own copy. The stylesheet is beside the one of the app,
  // because PostCSS reads a path such as `source("../src")` from there.
  const [entry, side] = ["__trueline__.js", "__trueline_direction__.js"].map((name) => join(app, name));
  const sheet = join(styles ? dirname(styles) : app, "__trueline__.css");
  const place = (file) => JSON.stringify(`./${relative(dirname(sheet), resolve(app, file)).replaceAll("\\", "/")}`);
  const files = await bundle(components);
  if (!(files instanceof Error)) return { files, styles, broken: [] };
  const alone = [];
  for (const c of components) alone.push([c, await bundle([c])]);
  const without = left.length ? ` These plugins of your Vite settings are left out here, because they can do more than build a component: ${left.join(", ")}.` : "";
  const broken = alone.filter(([, r]) => r instanceof Error).map(([component, error]) => ({ component, error: error.message + without }));
  const good = alone.filter(([, r]) => !(r instanceof Error)).map(([c]) => c);
  const rest = good.length ? await bundle(good) : new Map();
  if (rest instanceof Error) throw rest;
  return { files: rest, styles, broken };

  async function bundle(list) {
    // Tailwind does not read the design folder of an app, and an example can have classes that nothing else has.
    const look = [`@import ${place(styles ?? "")};`, ...list.map((c) => `@source ${place(c.example)};`)].join("\n");
    const source = [
      styles && `import ${JSON.stringify(sheet)};`,
      readFileSync(HARNESS, "utf8"),
      `start({ ${list.map((c) => `${JSON.stringify(c.name)}: () => import(${JSON.stringify(resolve(app, c.example))})`).join(", ")} });`,
    ];
    const plugin = {
      name: "trueline-page",
      enforce: "pre",
      resolveId(id, by) {
        if (id === "trueline:direction") return side;
        if ([entry, side, sheet].includes(id)) return id;
        // An alias of the tsconfig only counts for files that it includes, and `design` is often not one of them.
        const example = by && list.find((c) => resolve(app, c.example) === by);
        return example && !id.startsWith(".") ? this.resolve(id, resolve(app, example.path), { skipSelf: true }) : null;
      },
      load: (id) => ({ [entry]: source.filter(Boolean).join("\n"), [side]: direction(app), [sheet]: look })[id] ?? null,
    };
    try {
      const built = await vite.build({
        ...config,
        configFile: false,
        mode: "development",
        logLevel: "silent",
        publicDir: false,
        base: "/",
        define: { ...config.define, "process.env.NODE_ENV": '"development"' },
        // A workspace can have a second React, for a phone app. The plugin that makes sure of one is often left out here.
        resolve: { tsconfigPaths: true, ...config.resolve, dedupe: [...(config.resolve?.dedupe ?? []), "react", "react-dom"] },
        plugins: [plugin, ...config.plugins],
        build: {
          write: false,
          minify: false,
          cssMinify: false,
          cssCodeSplit: false,
          modulePreload: false,
          rollupOptions: { input: entry, output: { entryFileNames: "trueline.js" } },
        },
      });
      const { output } = [built].flat()[0];
      return new Map(output.map((f) => [`/${f.fileName}`, { body: Buffer.from(f.code ?? f.source), type: TYPES[extname(f.fileName)] }]));
    } catch (error) {
      return Object.assign(new Error(tidy(error, app)), { cause: error });
    }
  }
}

const TYPES = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".woff": "font/woff" };

/** The first line that says something, with paths from the app's folder. */
function tidy(error, app) {
  const text = error.message.replaceAll(/\x1b\[[0-9;]*m/g, "");
  const line = text.split("\n").find((l) => l.trim() && !/^(Build failed|\[plugin|Could not load)/.test(l.trim())) ?? text;
  return line.trim().replaceAll(`${app}/`, "").slice(0, 300);
}

/** The page itself. Its own styles are in the lowest layer, so the app's win. */
export function html(files) {
  const css = [...files.keys()].filter((f) => f.endsWith(".css"));
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Trueline</title>
<style>@layer trueline { body { margin: 0; background: var(--background); color: var(--foreground); } }</style>
${css.map((f) => `<link rel="stylesheet" href="${f}">`).join("\n")}
</head>
<body><div id="root"></div><script type="module" src="/trueline.js"></script></body>
</html>`;
}
