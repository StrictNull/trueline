// Pages that are already running, and what goes in and comes out.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "../index.mjs";
import { Report } from "../lib/report.mjs";
import { BUTTON, contract } from "./contracts.mjs";

const app = fileURLToPath(new URL("app", import.meta.url));

const page = (body, css = "") => `<!doctype html><html lang="en"><head><title>Orders</title><meta name="viewport" content="width=device-width">
<style>body{font:16px/1.5 sans-serif;color:#1a1a1a;background:#fff}button{min-height:36px}:focus-visible{outline:3px solid #1d4ed8;outline-offset:2px}${css}</style></head>
<body><main><h1>Orders</h1>${body}</main></body></html>`;

describe("addresses", () => {
  const LONG = "Guests get the full price back until 14 days before the event starts.";
  const LINKS = `<ul>${'<li style="height:40px"><a href="/x">All orders</a></li>'.repeat(60)}</ul>`;
  /** The page, and the rule that has to find what is wrong with it. */
  const PAGES = {
    good: [page(`<a href="/x">All orders</a> <button>Refund</button><p>${LONG}</p><label>Name <input value="Kari"></label>`)],
    // Nothing here is wrong, and all of it looks like it could be.
    tricky: [page(`
      <a href="#main" class="skip">Skip the menu</a>
      <h2 class="art">Paid <kbd>K</kbd></h2>
      <div aria-hidden="true" style="width:560px;white-space:nowrap;overflow:hidden;max-width:100%">${LONG}</div>
      <pre style="overflow:auto" tabindex="0">${LONG}</pre>
      <span style="position:absolute;width:1px;height:1px;overflow:hidden;white-space:nowrap">${LONG}</span>
      <div style="display:flex;align-items:center;border:1px solid #767676;width:200px;min-height:36px"><input aria-label="Find" style="border:0;height:16px;padding:0"></div>
      <button style="background:#00504b;color:#f8fdfe;border:0">Pay</button>
      <div style="height:60px;overflow:auto" tabindex="0">${"<div style='height:44px'><button>Refund</button></div>".repeat(4)}</div><p>${LONG}</p>
      <p style="width:150px">Read what we do <a href="/x">when a concert is cancelled</a> and how long it takes.</p>
      <iframe title="Preview" srcdoc="<button></button>"></iframe>
      <label>Day <input type="date" style="min-height:28px"></label> <label>Doors <input type="datetime-local" style="min-height:28px"></label>
      <div style="position:relative"><textarea aria-label="Code" style="color:transparent;font:inherit;width:200px">Paid</textarea></div>`,
      ".skip{position:absolute;left:-999px}.skip:focus{left:8px;top:8px;background:#fff}.art{background:linear-gradient(#111,#333);color:#fff;padding:8px}kbd{color:#fff}"),
    ],
    gradient: [page('<h2 class="art">Paid</h2>', ".art{background:linear-gradient(#ddd,#eee);color:#fff;padding:8px}"), "contrast-text"],
    lost: [page('<a href="#main" style="position:absolute;left:-999px">Skip the menu</a>'), "focus-visible", /outside the screen/],
    rows: [page('<p class="faint">Paid</p><p class="faint">Refunded</p><p class="faint">Waiting</p>', ".faint{color:#aaa}"), "contrast-text", /The same for 2 more like it/],
    allowed: [page('<div data-trueline-allow="contrast-text: Shows what too little contrast looks like."><p class="faint">Paid</p></div>', ".faint{color:#aaa}")],
    excuse: [page('<p class="faint" data-trueline-allow="contrast-text">Paid</p>', ".faint{color:#aaa}"), "contrast-text", /has no reason/],
    axe: [page('<button></button>'), "control-name"],
    // As behind an open dialog.
    locked: [page('<p class="faint">Paid</p>', "html,body{height:100%}body{overflow:hidden}.faint{color:#aaa;margin-top:1500px}"), "contrast-text"],
    bolted: [page('<p class="faint">Paid</p>', "html,body{height:100%}html{overflow:hidden}.faint{color:#aaa;margin-top:1500px}"), "contrast-text"],
    // Wider than the screen on purpose, in a page that nobody can scroll sideways.
    glow: [page(`<div style="position:relative;height:200px"><img alt="" src="data:," class="glow"></div><p>${LONG}</p>`, "body{overflow-x:hidden}.glow{position:absolute;left:-200px;top:0;width:1900px;height:200px;background:#eee}")],
    shell: [page('<aside aria-label="Filter"><p>All orders</p></aside>', "html,body{height:100%}body{overflow:hidden}aside{position:absolute;top:0;left:100%;width:300px}")],
    // Nobody can read the end of this one. The glow behind it has nothing to read.
    cut: [page(`<div class="glow"></div><table style="width:700px"><tr><td>${LONG}</td></tr></table>`, "body{overflow-x:hidden}.glow{position:absolute;left:0;top:0;width:1900px;height:9px;background:#eee}"), "reflow", /past the side on a screen 320 px wide/],
    // To look at the button we put it in the middle, which scrolls the box past the first lines. People cannot scroll in it.
    lamp: [page(`<section><p>${`${LONG} `.repeat(3)}</p><button style="margin-top:230px">Refund</button><div aria-hidden="true" class="glow"></div></section>`, "section{position:relative;height:600px;overflow:hidden}.glow{position:absolute;top:500px;width:200px;height:500px}")],
    // Two fonts and one for code, light letters that are large, a chosen tab, and the same button at every row.
    calm: [page(`<h2 class="a">Paid</h2><h2 style="font-family:Georgia Condensed,Georgia">Waiting</h2><p style="max-width:55ch">${`${LONG} `.repeat(4)}</p><code>npx</code><h3>Kari</h3><h2 class="b">Refunds</h2>
      <div role="tablist"><button role="tab" aria-selected="true" class="main">All</button></div><button class="main">Refund</button><button class="main">Refund</button>
      <div style="height:900px"></div><button class="main">Save</button>`, "button{font:inherit}.a{font-family:Georgia}code{font-family:Courier}.b{font-weight:300}:root{--primary:#1d4ed8}.main{background:#1d4ed8;color:#fff}")],
    fonts: [page('<h2 class="a">Paid</h2><p class="b">Refunded</p>', ".a{font-family:Georgia}.b{font-family:Verdana}"), "font-count", /^This page has 3 fonts, without the one for code: .*Georgia/],
    specimen: [page('<div data-trueline-allow="font-count: Shows other designs."><h2 class="a">Paid</h2><p class="b">Refunded</p></div>', ".a{font-family:Georgia}.b{font-family:Verdana}")],
    thin: [page('<p class="a">Paid</p>', ".a{font-weight:300}"), "thin-text", /weight 300 at 16 px/],
    hair: [page('<p class="a">Paid</p>', ".a{font-weight:200;font-size:40px}"), "thin-text"],
    lines: [page(`<p>${`${LONG} `.repeat(9)}</p>`), "line-length", /^Lines of about 1\d\d characters/],
    fine: [page(`<p class="a">${`${LONG} `.repeat(4)}</p>`, ".a{font-size:13px;width:400px}"), "body-size", /at 13 px/],
    // Tailwind 3 has three numbers in the variable.
    mains: [page('<button class="main">Save</button> <a class="main" href="/x">Publish</a>', ":root{--primary:0 0% 9%}.main{background:#171717;color:#fff}"), "main-action", /^"Save" and "Publish" are both main buttons/],
    skips: [page("<h2>Paid</h2><h4>Kari</h4>"), "heading-order", /^Goes from level 2 to level 4\. Use level 3/],
    twice: [page("<h1>Paid</h1>"), "heading-order", /has 2 headings with level 1/],
    untitled: [page("<p>Paid</p>").replace("<h1>Orders</h1>", ""), "heading-order", /no `h1`/],
    chosen: [page('<p class="a" data-trueline-allow="thin-text: The letters of the brand.">Paid</p>', ".a{font-weight:300}")],
    dark: [page("<p>Paid</p>", "@media (prefers-color-scheme:dark){body{color:#444;background:#111}}"), "contrast-text", /in dark mode/],
    ring: [page('<button class="a">Refund</button>', ".a:focus-visible{outline:none}"), "focus-visible"],
    // All of them are looked at, also when there is nothing to see at the first one.
    ringless: [page('<div><button class="a">Refund</button> <button class="a">Cancel</button></div><div><button class="a">Next</button></div>', ".a:focus-visible{outline:none}"), "focus-visible", /The same for 2 more like it/],
    trap: [page('<button onkeydown="event.key==\'Tab\'&&event.preventDefault()">Refund</button><button>Next</button>'), "focus-trap"],
    order: [page('<button>Refund</button><button tabindex="3">Next</button>'), "tab-order"],
    // On the way down the links come up from under the bar, and on the way back they go under the one at the top.
    footer: [page(`${LINKS}<footer class="bar">Total 1 200 kr</footer>`, ".bar{position:fixed;bottom:0;left:0;right:0;height:90px;background:#eee}"), "focus-visible", /^<footer> "Total 1 200 kr" lies on top of it when it gets keyboard focus/],
    header: [page(`<header class="bar">All orders</header>${LINKS}`, ".bar{position:sticky;top:0;height:90px;background:#eee}"), "focus-visible", /^<header> "All orders" lies on top of it/],
    padded: [page(`<header class="bar">All orders</header>${LINKS}<footer class="bar">Total 1 200 kr</footer>`, "html{scroll-padding:100px 0}.bar{position:sticky;top:0;bottom:0;height:90px;background:#eee}")],
    small: [page(`<header class="bar">All orders</header>${LINKS}`, "@media(max-width:700px){.bar{position:sticky;top:0;height:90px;background:#eee}}"), "focus-visible", /lies on top of it when it gets keyboard focus at 200% zoom, so/],
    // Seen through a bar like this one, and never under it.
    glass: [page(`${LINKS}<footer class="bar"></footer>`, ".bar{position:fixed;bottom:0;left:0;right:0;height:90px;background:#ccc4}")],
    // A long menu comes first, and only the button after it has no ring.
    menu: [page(`<nav aria-label="Docs"><ul>${'<li><a href="/x">All orders</a></li>'.repeat(100)}</ul></nav><button class="a">Refund</button>`, ".a:focus-visible{outline:none}"), "focus-visible"],
    // Nobody comes to the last one, and nothing in the page says that it is a dialog.
    round: [page('<button id="a">Refund</button><button onkeydown="event.key==\'Tab\'&&(event.preventDefault(),a.focus())">Cancel</button><button>Next</button>')],
    target: [page('<div style="display:flex"><button class="a" aria-label="Up">+</button><button class="a" aria-label="Down">-</button></div>', ".a{width:18px;height:18px;min-height:0;padding:0}"), "target-size"],
    wide: [page(`<table style="width:700px"><tr><td>${LONG}</td></tr></table>`), "reflow", /past the side on a screen 320 px wide/],
    // Too wide for a large screen too, and the link next to it is only waiting for the keyboard.
    wider: [page(`<a href="#main" class="skip">Skip the menu</a><table style="width:1500px"><tr><td>${LONG}</td></tr></table>`, ".skip{position:absolute;left:-999px}.skip:focus{left:8px;background:#fff}"), "reflow", /Reaches 2\d\d px past the side on a screen 1280 px wide/],
    // The browser scrolls to the left when the body says so.
    rtl: [page(`<table style="width:700px"><tr><td>${LONG}</td></tr></table>`).replace("<body>", '<body dir="rtl">'), "reflow", /Reaches 3\d\d px past the side on a screen 320 px wide/],
    zoom: [page(`<div style="width:560px;height:28px;overflow:hidden;max-width:100%">${LONG}</div>`), "reflow"],
    spacing: [page(`<div style="height:44px;width:280px;line-height:1.2;overflow:hidden">Guests get the full price back until 14 days before the event.</div>`), "text-spacing"],
  };
  let server;
  let result;
  before(async () => {
    server = createServer((req, res) => res.setHeader("content-type", "text/html").end(PAGES[req.url.slice(1)]?.[0] ?? page("")));
    await new Promise((done) => server.listen(0, "127.0.0.1", done));
    const urls = Object.keys(PAGES).map((name) => `http://127.0.0.1:${server.address().port}/${name}`);
    result = await run({ app, urls, modes: ["light", "dark", "forced-colors"] });
  });
  after(() => server.close());

  for (const [name, [, rule, words = /./]] of Object.entries(PAGES)) {
    test(rule ? `${name} is caught by ${rule}` : `${name} is quiet`, () => {
      const found = result.findings.filter((f) => f.file.endsWith(`/${name}`));
      if (rule) assert.ok(found.some((f) => f.rule === rule && words.test(f.message)), JSON.stringify(found, null, 1));
      else assert.deepEqual(found, []);
      if (name === "wider") assert.equal(found.length, 1, JSON.stringify(found, null, 1));
      const { checks, skipped } = result.tested.find((t) => t.name.endsWith(`/${name}`));
      const says = { round: /^After 2 stops Tab goes back to <button> "Refund"/, menu: /^95 stops were not measured, because they are written like 5 others that were\.$/ }[name];
      if (says) assert.ok(skipped.some((s) => says.test(s.reason)), JSON.stringify(skipped));
      if (name === "menu") assert.deepEqual([checks["focus-order"], checks["focus-visible"]], [101, 6]);
      for (const check of ["axe", "target-size", "reflow", "zoom", "text-spacing"]) assert.ok(check in checks, `${check} was tested`);
    });
  }
});

/** An app with a sign-in: some pages send you on when nobody is signed in, and one of them only does so in the browser. */
describe("a page behind a sign-in", () => {
  const SIGN_IN = page("<p>Sign in</p><button></button>");
  let server;
  let origin;
  let folder;
  const at = (path, more) => run({ app, urls: [origin + path], modes: ["light"], ...more });
  before(async () => {
    server = createServer((req, res) => {
      const signedIn = req.headers.cookie?.includes("session=kari");
      const to = (place) => res.writeHead(302, { location: place }).end();
      res.setHeader("content-type", "text/html");
      if (req.url === "/orders" && !signedIn) return to("/sign-in?next=/orders");
      if (req.url === "/tidy") return to("/tidy/?page=1");
      if (req.url === "/later") return res.end(page('<script>setTimeout(() => localStorage.user || history.pushState(null, "", "/sign-in"), 200)</script>'));
      if (req.url === "/hash") return res.end(page('<script>location.hash ||= "/sign-in"</script>'));
      res.end(req.url.startsWith("/sign-in") ? SIGN_IN : page("<p>Paid</p>"));
    });
    await new Promise((done) => server.listen(0, "127.0.0.1", done));
    origin = `http://127.0.0.1:${server.address().port}`;
    folder = mkdtempSync(join(tmpdir(), "trueline-session-"));
  });
  after(() => {
    server.close();
    rmSync(folder, { recursive: true });
  });

  test("another page is not tested in its place", async () => {
    for (const [path, opened] of [["/orders", "/sign-in?next=/orders"], ["/later", "/sign-in"], ["/hash", "/hash#/sign-in"]]) {
      await assert.rejects(at(path), (e) => e.message.startsWith(`${origin}${path}: `) && e.message.includes(`${origin}${opened} opens instead`), path);
    }
  });

  test("the same page with something behind its address is tested", async () => {
    const { tested } = await at("/tidy");
    assert.ok(tested[0].checks.axe);
  });

  test("a session opens it", async () => {
    const session = join(folder, "session.json");
    const cookie = { name: "session", value: "kari", domain: "127.0.0.1", path: "/", expires: -1, httpOnly: true, secure: false, sameSite: "Lax" };
    writeFileSync(session, JSON.stringify({ cookies: [cookie], origins: [{ origin, localStorage: [{ name: "user", value: "Kari" }] }] }));
    const { findings, tested } = await run({ app, urls: [`${origin}/orders`, `${origin}/later`], modes: ["light"], session });
    assert.deepEqual(findings, []);
    assert.ok(tested.every((t) => t.checks.axe));
  });

  test("a session that is no session says so", async () => {
    const wrong = join(folder, "wrong.json");
    writeFileSync(wrong, "{ cookies");
    await assert.rejects(at("/orders", { session: wrong }), /wrong\.json is no session/);
    await assert.rejects(at("/orders", { session: join(folder, "nothing.json") }), /nothing\.json cannot be read/);
  });
});

describe("a page that takes its time, and what has to be opened", () => {
  const FAINT = "style='color:#aaa'";
  const DIALOG = `<dialog aria-label="Refund"><p ${FAINT}>Amount</p><button autofocus onclick="this.closest('dialog').close()">Close</button></dialog>`;
  const PAGES = {
    // First a sign that it loads, then the page, in two steps.
    "/slow": page(`<p ${FAINT}>Loading</p><script>setTimeout(() => (document.querySelector("p").outerHTML = "<p>Almost</p>"), 300);
      setTimeout(() => (document.querySelector("p").outerHTML = "<p ${FAINT}>Paid</p>"), 700)</script>`),
    "/busy": page(`<div aria-busy="true"><p ${FAINT}>Loading</p></div><script>setTimeout(() => (document.querySelector("div").outerHTML = "<p>Paid</p>"), 1500)</script>`),
    "/dialog": page(`<nav aria-label="Orders"><a href="/x">Details</a></nav><button onclick="document.querySelector('dialog').showModal()">Refund this order</button>${DIALOG}`),
    "/two": page(`<nav aria-label="Orders"><a href="/x" ${FAINT}>Details</a></nav><footer><a href="/y" ${FAINT} class="b">Details</a></footer>`),
    "/mint": page('<p class="a">Paid</p><p class="b">Open</p>', '.dark .mint .a,[data-tone="dark blue"]>.mint .a,.dark.mint .b{color:#aaa}'),
  };
  let server;
  let origin;
  const found = async (path, more) => {
    const { findings } = await run({ app, urls: [origin + path], modes: ["light"], ...more });
    return findings.map((f) => `${f.rule}: ${f.found.replace(": #aaaaaa on #ffffff", "")}`);
  };
  before(async () => {
    server = createServer((req, res) => res.setHeader("content-type", "text/html").end(PAGES[req.url] ?? page("")));
    await new Promise((done) => server.listen(0, "127.0.0.1", done));
    origin = `http://127.0.0.1:${server.address().port}`;
  });
  after(() => server.close());

  test("only what stays is tested", async () => {
    assert.deepEqual(await found("/slow"), ['contrast-text: <p> "Paid"']);
    assert.deepEqual(await found("/busy"), []);
  });

  test("a dialog is tested after a click on its button", async () => {
    assert.deepEqual(await found("/dialog"), []);
    // Part of a name is enough. The one button in it keeps the focus, which is right in a dialog.
    assert.deepEqual(await found("/dialog", { click: ["refund"] }), ['contrast-text: <p> "Amount" in <dialog> "Refund"']);
  });

  test("a name that is not there stops the run", async () => {
    await assert.rejects(found("/dialog", { click: ["Pay out"] }), /Nothing that can be clicked is called "Pay out" here/);
  });

  test("a theme inside another one goes on the body", async () => {
    const modes = Object.entries({ inside: ".dark .mint", attribute: '[data-tone="dark blue"] > .mint', both: ".dark.mint" }).map(([name, selector]) => ({ name, selector }));
    const { findings } = await run({ app, urls: [`${origin}/mint`], modes: ["light", "dark", ...modes] });
    assert.deepEqual(findings.map((f) => [f.found.slice(0, 10), f.modes]), [['<p> "Paid"', ["inside", "attribute"]], ['<p> "Open"', ["both"]]]);
  });

  test("two links with one name can be told apart", async () => {
    assert.deepEqual(await found("/two"), ['contrast-text: <a> "Details" in <nav> "Orders"', 'contrast-text: <a> "Details" in <footer>']);
  });
});

describe("input and output", () => {
  test("the findings have one order, whichever page is ready first", () => {
    const all = [["reflow", "light"], ["contrast-text", "dark"], ["target-size", "right-to-left"], ["contrast-text", "light"], ["reflow", "dark"]];
    const found = (list) => {
      const report = new Report({ file: "src/tag.jsx", order: ["light", "dark", "right-to-left"] });
      for (const [rule, mode] of list) report.add({ rule, mode, what: `${rule} ${mode}`, message: "Wrong." });
      return report.findings().map((f) => f.found.replace("src/tag.jsx: ", ""));
    };
    const want = ["contrast-text light", "reflow light", "contrast-text dark", "reflow dark", "target-size right-to-left"];
    assert.deepEqual([found(all), found(all.toReversed())], [want, want]);
  });

  test("text on a gradient is one finding, although the background is never quite the same", () => {
    const found = (list) => {
      const report = new Report({ file: "http://localhost/", order: ["light", "dark", "right-to-left"] });
      for (const [mode, on, over = true] of list) {
        report.add({ rule: "contrast-text", mode, at: { tag: "p", like: "p.faint", text: "Paid" }, what: `#ff6900 on ${on}`, colors: ["#ff6900", on], over, message: "Too faint." });
      }
      return report.findings().map((f) => [f.found.replace('<p> "Paid": ', ""), f.modes.join()]);
    };
    assert.deepEqual(found([["right-to-left", "#fffef9"], ["light", "#fffaf3"], ["dark", "#803000"]]), [["#ff6900 on #fffaf3", "light,right-to-left"], ["#ff6900 on #803000", "dark"]]);
    assert.equal(found([["light", "#fffef9", false], ["dark", "#fffaf3", false]]).length, 2);
  });

  test("a finding has the shape of the source checker and points at the part", async () => {
    const component = { name: "thing", path: "src/slots.jsx", example: "cases/smallTarget", contract: BUTTON };
    const { findings, tested } = await run({ app, css: "src/styles.css", modes: ["light"], components: [component] });
    assert.deepEqual(findings[0], {
      rule: "target-size", level: "warn", status: "new", file: "src/slots.jsx", line: 3, column: 43, found: "thing",
      message: "The area that can be pressed is 18 by 18 px and needs 24 by 24. It only passes where there is enough empty space around it. Make it larger, or give it an invisible area to press.",
      wcag: "2.5.8 AA", fix: { by: "agent" }, modes: ["light"],
    });
    assert.deepEqual(tested[0].modes, ["light"]);
    assert.deepEqual(tested[0].combinations, { tested: 1, total: 1 });
  });

  test("an example has its own classes and the tokens of the app", async () => {
    const component = { name: "label", path: "design/examples/label.jsx", example: "design/examples/label.jsx", contract: contract("none", { name: { required: false } }) };
    const at = fileURLToPath(new URL("tailwind", import.meta.url));
    const { findings } = await run({ app: at, css: "src/app.css", modes: ["light", { name: "light-theme", selector: ".light" }], components: [component] });
    assert.deepEqual(findings.map((f) => [f.rule, f.found, f.modes]), [["contrast-text", "<p> \"Paid\": #dddddd on #ffffff", ["light", "light-theme"]]]);
  });

  test("a warning in one mode does not hide what blocks in another", async () => {
    const component = { name: "near", path: "cases/near", example: "cases/near", contract: BUTTON };
    const { findings } = await run({ app, css: "src/styles.css", modes: ["light", "compact"], components: [component] });
    assert.deepEqual(findings.filter((f) => f.rule === "target-size").map((f) => [f.level, f.modes]), [["warn", ["light"]], ["block", ["compact"]]]);
  });

  // A path such as `source("../../src")` counts from the folder of the first stylesheet that PostCSS gets.
  test("PostCSS reads the stylesheet where the one of the app is", async () => {
    const component = { name: "label", path: "label.jsx", example: "label.jsx", contract: contract("none", { name: { required: false } }) };
    const { findings } = await run({ app: fileURLToPath(new URL("postcss", import.meta.url)), css: "src/app/globals.css", modes: ["light"], components: [component] });
    assert.deepEqual(findings.map((f) => [f.rule, f.found]), [["contrast-text", "<p> \"Paid\": #dddddd on #ffffff"]]);
  });

  // Such a plugin can set up a database when Vite starts, and what it prints is not part of the answer.
  test("settings of an app only help to build, and what they print is not in the answer", () => {
    const at = fileURLToPath(new URL("settings", import.meta.url));
    const before = readdirSync(at, { recursive: true });
    const components = ["price", "rate"].map((name) => ({ name, path: `src/${name}.jsx`, example: `design/examples/${name}.jsx`, contract: contract("none", { name: { required: false } }) }));
    const folder = mkdtempSync(join(tmpdir(), "trueline-settings-"));
    const input = join(folder, "input.json");
    writeFileSync(input, JSON.stringify({ app: at, modes: ["light"], components }));
    const done = spawnSync(process.execPath, [fileURLToPath(new URL("../index.mjs", import.meta.url)), input], { encoding: "utf8" });
    rmSync(folder, { recursive: true });
    assert.equal(done.status, 0, done.stderr);
    const { findings } = JSON.parse(done.stdout);
    assert.deepEqual(findings.map((f) => [f.rule, f.file]), [["contrast-text", "src/price.jsx"], ["render-error", "src/rate.jsx"]]);
    assert.equal(findings[0].found, "<p> \"Paid\": #dddddd on #ffffff");
    assert.match(findings[1].message, /virtual:rates.* These plugins of your Vite settings are left out here, .*: a-database\.$/);
    assert.deepEqual(readdirSync(at, { recursive: true }), before);
  });

  test("an example that cannot be built does not stop the others", async () => {
    const components = ["good", "missing"].map((name) => ({ name, path: `cases/${name}`, example: name === "good" ? "cases/good" : "src/missing.jsx", contract: BUTTON }));
    const { findings, tested } = await run({ app, css: "src/styles.css", modes: ["light"], components });
    assert.deepEqual(findings.map((f) => [f.rule, f.file]), [["render-error", "cases/missing"]]);
    assert.ok(tested.find((t) => t.name === "good").checks.axe);
    const missing = tested.find((t) => t.name === "missing");
    assert.deepEqual(missing.checks, {});
    assert.deepEqual(missing.skipped, [{ check: "everything", reason: "its example cannot be built" }]);
  });

  // It would pass otherwise, with a line that is easy to miss.
  test("an example that shows nothing is a finding", async () => {
    const components = ["stops", "nameless"].map((name) => ({ name, path: `cases/${name}`, example: `src/${name}.jsx`, contract: BUTTON }));
    const { findings, tested } = await run({ app, css: "src/styles.css", modes: ["light"], components });
    assert.deepEqual(findings.map((f) => [f.rule, f.level, f.file, f.message]), [
      ["render-error", "block", "cases/stops", "The example stops with an error while it loads: Cannot read the order"],
      ["render-error", "block", "cases/nameless", "The example has no default export, so there is nothing to show."],
    ]);
    assert.deepEqual(tested.map((t) => [t.checks, t.skipped.map((s) => s.reason)]), [[{}, ["its example stops with an error"]], [{}, ["its example has no default export"]]]);
  });

  test("combinations over the limit are named", async () => {
    const props = Object.fromEntries(["a", "b", "c", "d"].map((n) => [n, { values: ["1", "2", "3", "4"], default: "1" }]));
    const component = { name: "text", path: "cases/text", example: "cases/text", contract: contract("none", { name: { required: false } }, props) };
    const { tested } = await run({ app, css: "src/styles.css", modes: ["light"], components: [component] });
    assert.deepEqual(tested[0].combinations, { tested: 120, total: 256, leftOut: "136 combinations, all with 3 or more options changed at once." });
  });

  test("a page that does not answer is an error", async () => {
    await assert.rejects(run({ app, urls: ["http://localhost:9/"], modes: ["light"] }), /http:\/\/localhost:9\/: The page cannot be opened/);
  });

  test("unknown modes are refused", async () => {
    await assert.rejects(run({ app, modes: ["drak"] }), /Unknown mode `drak`/);
    await assert.rejects(run({ app, modes: [{ name: "brand", selector: "main > p" }] }), /Use a class or an attribute/);
  });
});
