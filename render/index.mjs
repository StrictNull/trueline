// node render/index.mjs input.json
// Reads what to test, prints findings as JSON. README.md describes both.
import { readFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { resolve } from "node:path";
import * as address from "./lib/address.mjs";
import { build, find, html } from "./lib/build.mjs";
import * as component from "./lib/component.mjs";
import { Report, slots } from "./lib/report.mjs";
import { MODES, Stage, mode } from "./lib/stage.mjs";

/** Pages that work at the same time, in one browser. */
const PAGES = Math.max(2, Math.min(6, Math.floor(availableParallelism() / 2)));

export async function run(input) {
  const started = performance.now();
  const { app, components = [], urls = [], css, session, click } = input;
  const absent = ["playwright", "axe-core"].filter((name) => !find(name, import.meta.dirname));
  if (absent.length) throw new Error(`The render checks need ${absent.join(" and ")}. Run \`npm install --save-dev ${absent.join(" ")}\`.`);
  if (session) saved(session);
  const modes = { ...MODES };
  const wanted = (input.modes ?? Object.keys(MODES)).map((m) => {
    if (typeof m !== "string") return (modes[m.name] = mode(m)), m.name;
    if (!MODES[m]) throw new Error(`Unknown mode \`${m}\`. Use one of ${Object.keys(MODES).join(", ")}, or give it a selector.`);
    return m;
  });
  const folder = resolve(app);
  const places = slots(folder, components);
  const reports = new Map();
  const queue = [];
  let files = null;

  if (components.length) {
    const built = await build(folder, components, css);
    files = built.files.set("/", { body: Buffer.from(html(built.files)), type: "text/html" });
    for (const given of components) {
      const c = { ...given, contract: { parts: {}, props: {}, states: [], tokens: {}, ...given.contract } };
      const report = new Report({ file: c.path, example: c.example, contract: c.contract, places, order: wanted });
      reports.set(c.name, report);
      const broken = built.broken.find((b) => b.component === given);
      if (broken) report.broken("its example cannot be built", `The example cannot be built: ${broken.error}`);
      else queue.push(...component.jobs(c, report, wanted).map((job) => ({ ...job, report, files })));
    }
    if (!built.styles) for (const r of reports.values()) r.skip("contrast", "No stylesheet that loads Tailwind was found, so the components have no styles.");
  }
  for (const url of urls) {
    const report = new Report({ file: url, order: wanted });
    reports.set(url, report);
    queue.push(...address.jobs(url, report, wanted, { session, click }).map((job) => ({ ...job, report, files: null, session })));
  }

  const { chromium } = await import("playwright");
  const browser = await chromium.launch().catch((e) => {
    throw new Error(/Executable doesn't exist/.test(e.message) ? "The browser is not installed. Run `npx playwright install chromium`." : e.message.split("\n")[0]);
  });
  try {
    await Promise.all(Array.from({ length: Math.min(PAGES, queue.length) }, () => work(browser, queue, modes)));
  } finally {
    await browser.close();
  }

  const all = [...reports];
  const closed = all.filter(([, r]) => r.closed).map(([url, r]) => `${url}: ${r.closed}`);
  if (closed.length) throw new Error(closed.join("\n"));
  // A dialog also shows what is wrong with the input in it. The component itself tells it best.
  const own = all.flatMap(([, r]) => r.findings().filter((f) => f.file === r.file));
  const rest = all.flatMap(([, r]) => r.findings().filter((f) => f.file !== r.file));
  const same = (a, b) => ["rule", "level", "file", "line", "found"].every((k) => a[k] === b[k]);
  return {
    findings: [...own, ...rest].filter((f, i, list) => list.findIndex((o) => same(o, f)) === i),
    tested: all.map(([name, r]) => ({
      name,
      modes: wanted.filter((m) => r.modes.has(m)),
      ...(r.combinations && { combinations: r.combinations, examples: r.examples ?? 0 }),
      checks: r.checks,
      skipped: r.gaps(),
    })),
    seconds: Math.round(performance.now() - started) / 1000,
  };
}

/** Stops when this is not the file with cookies that Playwright saves. What is in it is secret, so no message shows any of it. */
function saved(file) {
  let text;
  try {
    text = readFileSync(file, "utf8");
  } catch {
    throw new Error(`${file} cannot be read. Save a session with \`npx playwright open --save-storage=<file> <address>\`.`);
  }
  let state;
  try {
    state = JSON.parse(text);
  } catch {}
  if (!Array.isArray(state?.cookies)) throw new Error(`${file} is no session that Playwright saved. Make one with \`npx playwright open --save-storage=<file> <address>\`.`);
}

/** A page that reloads in the middle of a test can leave it waiting for something that never comes. */
const LONGEST = 120_000;

function within(ms, work) {
  let timer;
  const late = new Promise((_, stop) => {
    timer = setTimeout(() => stop(new Error(`This took longer than ${ms / 1000} seconds, so it was stopped.`)), ms);
  });
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}

async function work(browser, queue, modes) {
  for (let job; (job = queue.shift()); ) {
    const stage = await Stage.open(browser, job.files, modes, job);
    const from = performance.now();
    try {
      await within(LONGEST, job.run(stage));
    } catch (error) {
      if (error.closed) job.report.closed = error.message;
      if (error.broken) job.report.broken(error.broken, error.message);
      // One part that cannot run says so and leaves the others alone.
      else job.report.skip(job.name.split(": ").at(-1), error.message.split("\n")[0]);
      if (process.env.TRUELINE_DEBUG) console.error(job.name, error);
    } finally {
      await stage.close();
    }
    if (process.env.TRUELINE_DEBUG) console.error(`${Math.round(performance.now() - from)} ms  ${job.name}`);
  }
}

if (process.argv[1] && import.meta.filename === resolve(process.argv[1])) {
  try {
    if (!process.argv[2]) throw new Error("Give it a JSON file: node render/index.mjs input.json");
    const input = JSON.parse(readFileSync(process.argv[2], "utf8"));
    if (!input.app) throw new Error("The input has no `app`, the folder of the app to test.");
    input.app = resolve(input.app);
    // Tailwind's PostCSS plugin looks for classes in the current folder.
    process.chdir(input.app);
    // The settings of an app can print something too. The answer has the last line for itself.
    const print = process.stdout.write.bind(process.stdout);
    process.stdout.write = (_, ...rest) => (rest.find((r) => typeof r === "function")?.(), true);
    print(`\n${JSON.stringify(await run(input))}\n`);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 2;
  }
}
