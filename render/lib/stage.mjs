// One browser page with a component or an address on it.
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { decode } from "./png.mjs";

const IN_PAGE = fileURLToPath(new URL("in-page.js", import.meta.url));
export const HOME = "http://localhost/";
const WIDE = { width: 1280, height: 800 };

/** `attributes` go on the root element, `body` on the body, `media` is what the browser reports. */
export const MODES = {
  light: { media: { colorScheme: "light" } },
  dark: { attributes: { class: "dark", "data-theme": "dark" }, media: { colorScheme: "dark" } },
  "more-contrast": { attributes: { "data-contrast": "more" }, media: { contrast: "more" } },
  compact: { attributes: { "data-density": "compact" } },
  "right-to-left": { attributes: { dir: "rtl" } },
  "reduced-motion": { attributes: { "data-motion": "reduced" }, media: { reducedMotion: "reduce" } },
  "forced-colors": { media: { forcedColors: "active" } },
};

/** The attributes of an element that answers to `.night` or `[data-brand="b"]`. */
function asked(selector) {
  const attributes = {};
  for (const [, c, key, value] of selector.matchAll(/\.([\w-]+)|\[([\w-]+)(?:=["']?([^"'\]]*)["']?)?\]/g)) {
    if (c) attributes.class = [attributes.class, c].filter(Boolean).join(" ");
    else attributes[key] = value ?? "";
  }
  return attributes;
}

/** A mode of the resolver file. Of a selector such as `.dark .brand-b`, the last part is about something inside, so it goes on the body. */
export function mode({ name, selector }) {
  const parts = selector.trim().split(/[\s>]+(?![^[]*\])/);
  const body = parts.length > 1 ? asked(parts.pop()) : {};
  const attributes = asked(parts.join(""));
  if (!Object.keys({ ...attributes, ...body }).length) throw new Error(`Cannot read the selector \`${selector}\` of the mode ${name}. Use a class or an attribute.`);
  return { ...MODES[name], attributes, body };
}

/** Without the page there is nothing to say about it, so this ends the whole run. */
const closed = (message) => Object.assign(new Error(message), { closed: true });

/** The example has nothing to show, which is a mistake in it. */
const broken = (why, message) => Object.assign(new Error(message), { broken: why });

/** What makes two addresses the same page: not a slash at the end, not a question behind it, and the route when that comes after a `#`. */
function place(address) {
  const { origin, pathname, hash } = new URL(address);
  const route = /^#!?(\/.*)$/.exec(hash)?.[1] ?? "";
  return [origin, pathname, route.split("?")[0]].map((part) => part.replace(/\/+$/, "")).join("\n");
}

export class Stage {
  /** `touch` gives a phone: a small screen, and fingers instead of a mouse. `session` is what Playwright saved after a sign-in. */
  static async open(browser, files, modes, { touch, session } = {}) {
    const screen = touch ? { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true } : { viewport: WIDE };
    const context = await browser.newContext({ ...screen, storageState: session });
    await context.addInitScript({ path: createRequire(import.meta.url).resolve("axe-core/axe.min.js") });
    await context.addInitScript({ path: IN_PAGE });
    if (files) {
      await context.route("**/*", (route) => {
        const url = new URL(route.request().url());
        const file = url.host === "localhost" && files.get(decodeURIComponent(url.pathname));
        return file ? route.fulfill({ body: file.body, contentType: file.type }) : route.abort();
      });
    }
    const page = await context.newPage();
    // A dialog of the browser would stop everything.
    page.on("dialog", (d) => d.dismiss().catch(() => {}));
    const stage = new Stage();
    Object.assign(stage, { context, page, modes, cdp: await context.newCDPSession(page), current: null, width: WIDE.width, errors: [] });
    page.on("pageerror", (e) => stage.errors.push(e.message));
    return stage;
  }

  close() {
    return this.context.close();
  }

  /** Runs a function of `window.trueline`. */
  call(name, ...args) {
    return this.page.evaluate(([n, a]) => window.trueline[n](...a), [name, args]);
  }

  async visit(url) {
    this.errors = [];
    const answer = await this.page.goto(url, { waitUntil: "load" }).catch((e) => {
      throw closed(`The page cannot be opened: ${/net::(\w+)/.exec(e.message)?.[1] ?? e.message.split("\n")[0]}.`);
    });
    if (answer?.status() >= 400) throw closed(`The page cannot be tested: the server answers ${answer.status()}.`);
  }

  /** An app can send people on, most often to its sign-in. What is wrong there is not wrong here. */
  arrived(url, session) {
    const opened = this.page.url();
    if (place(opened) === place(url)) return;
    const help = session
      ? "The session does not open this page. It can have ended, so save a new one."
      : "To test that page, give its address. For a page behind a sign-in, add a session with --session.";
    throw closed(`${opened} opens instead. ${help}`);
  }

  /**
   * Waits until nothing loads and nothing new appears, because an app often shows a page in steps. A page that never stops
   * gets no more than `limit`.
   */
  async quiet(calm = 500, limit = 10_000) {
    await this.page.waitForLoadState("networkidle", { timeout: limit }).catch(() => {});
    const settled = ([calm, limit]) =>
      new Promise((done) => {
        let timer;
        const again = () => (clearTimeout(timer), (timer = setTimeout(check, calm)));
        const check = () => (document.querySelector('[aria-busy="true"]')?.checkVisibility() ? again() : done());
        again();
        new MutationObserver(again).observe(document, { childList: true, subtree: true, characterData: true });
        setTimeout(done, limit);
      });
    // The page can load again in the middle of this.
    await this.page.evaluate(settled, [calm, limit]).catch(() => this.page.waitForLoadState("networkidle", { timeout: limit }).catch(() => {}));
  }

  /** Clicks on what people know by this name, such as the button that opens a dialog. */
  async pick(name) {
    for (const exact of [true, false]) {
      for (const role of ["button", "link", "tab", "menuitem", "combobox", "checkbox", "switch", "radio", "option"]) {
        const found = this.page.getByRole(role, { name, exact }).filter({ visible: true }).first();
        if (!(await found.count())) continue;
        await found.click({ timeout: 5000 }).catch((e) => {
          throw closed(`"${name}" cannot be clicked: ${e.message.split("\n")[0]}`);
        });
        return this.quiet(300);
      }
    }
    throw closed(`Nothing that can be clicked is called "${name}" here.`);
  }

  /** Loads one component and gives the names of its examples. */
  async load(component) {
    await this.visit(HOME);
    await this.page.waitForFunction(() => window.trueline?.ready, null, { timeout: 10_000 }).catch(() => {
      throw new Error(`The page did not start. ${this.errors[0] ?? ""}`);
    });
    this.component = component;
    const { names, error } = await this.page.evaluate((name) => ((window.trueline.name = name), window.trueline.examples(name)), component.name);
    if (error !== undefined) throw broken("its example stops with an error", `The example stops with an error while it loads: ${error}`);
    if (!names.includes("default")) throw broken("its example has no default export", "The example has no default export, so there is nothing to show.");
    return names;
  }

  async set(name) {
    const { attributes = {}, body = {}, media = {} } = this.modes[name];
    this.current = name;
    await this.page.emulateMedia({ colorScheme: "light", contrast: "no-preference", reducedMotion: "no-preference", forcedColors: "none", ...media });
    await this.page.evaluate(
      ([mine, others, inside]) => {
        const root = document.documentElement;
        const names = (o) => (o.class ?? "").split(" ").filter(Boolean);
        for (const o of others) {
          root.classList.remove(...names(o));
          for (const key of Object.keys(o)) if (key !== "class") root.removeAttribute(key);
        }
        const put = (element, o) => {
          element.classList.add(...names(o));
          for (const [key, value] of Object.entries(o)) if (key !== "class") element.setAttribute(key, value);
        };
        put(root, mine);
        // This one stays, because each mode with a selector gets a page of its own.
        put(document.body, inside);
      },
      [attributes, Object.values(this.modes).map((m) => m.attributes ?? {}), body],
    );
  }

  /** Shows these combinations and nothing else. Movement is off unless `moving`. */
  async mount(cells, { moving = false } = {}) {
    await this.page.mouse.move(0, 0);
    await this.call("still", !moving);
    await this.call("mount", cells);
    await this.page.evaluate(() => document.fonts.ready.then(() => window.trueline.idle()));
    return this.page.evaluate(() => window.trueline.crashes);
  }

  size(width = WIDE.width, height = WIDE.height) {
    this.width = width;
    return this.page.setViewportSize({ width, height });
  }

  snapshot() {
    return this.call("snapshot");
  }

  /** Does something and gives the state before and after. */
  async watch(action, limit = 300) {
    const before = await this.snapshot();
    await action();
    return { before, after: await this.call("settle", before, limit) };
  }

  press(key) {
    return this.page.keyboard.press(key);
  }

  /** Focus as if it came from the keyboard. */
  async focus(ref) {
    // Any key that is not a modifier tells the browser to show focus.
    await this.press("F9");
    return this.call("focus", ref);
  }

  async point(ref) {
    const { x, y, width, height } = await this.page.evaluate((r) => {
      window.trueline.refs[r].scrollIntoView({ block: "nearest", behavior: "instant" });
      return window.trueline.box(r);
    }, ref);
    await this.page.mouse.move(x + width / 2, y + height / 2);
  }

  async click(ref) {
    await this.point(ref);
    await this.page.mouse.down();
    await this.page.mouse.up();
  }

  async picture({ x, y, width, height }) {
    const { data } = await this.cdp.send("Page.captureScreenshot", { format: "png", optimizeForSpeed: true, clip: { x, y, width, height, scale: 1 } });
    return decode(Buffer.from(data, "base64"));
  }

  async handle(ref) {
    const { result } = await this.cdp.send("Runtime.evaluate", { expression: `window.trueline.refs[${ref}]` });
    return result.objectId;
  }

  /** The role, name and states the browser gives to assistive technology. */
  async accessible(ref) {
    const { nodes } = await this.cdp.send("Accessibility.getPartialAXTree", { objectId: await this.handle(ref), fetchRelatives: false });
    return readable(nodes[0]);
  }

  /** Every element with this role, in the whole page. */
  async withRole(role) {
    const { result } = await this.cdp.send("Runtime.evaluate", { expression: "document.documentElement" });
    const names = { image: ["image", "img"], separator: ["separator", "splitter"] }[role] ?? [role];
    const found = [];
    for (const name of names) {
      const { nodes } = await this.cdp.send("Accessibility.queryAXTree", { objectId: result.objectId, role: name });
      for (const node of nodes.filter((n) => !n.ignored && n.backendDOMNodeId)) {
        const { object } = await this.cdp.send("DOM.resolveNode", { backendNodeId: node.backendDOMNodeId });
        const { result: ref } = await this.cdp.send("Runtime.callFunctionOn", {
          objectId: object.objectId,
          functionDeclaration: "function () { return this.closest?.('[data-trueline]') ? -1 : window.trueline.ref(this); }",
          returnByValue: true,
        });
        if (ref.value >= 0) found.push({ ref: ref.value, ...readable(node) });
      }
    }
    return found;
  }

  /** Whether assistive technology still gets the page behind an open layer. */
  async behind() {
    const { result } = await this.cdp.send("Runtime.evaluate", { expression: `document.querySelector('[data-trueline="before"]')` });
    const { nodes } = await this.cdp.send("Accessibility.getPartialAXTree", { objectId: result.objectId, fetchRelatives: false });
    const modal = await this.page.evaluate(() => !!document.querySelector('[aria-modal="true"],dialog:modal'));
    return !nodes[0].ignored && !modal;
  }

  /** Puts every control in a state such as `hover` without a mouse. An empty list takes it away. */
  async force(states) {
    await this.cdp.send("DOM.enable");
    await this.cdp.send("CSS.enable");
    const { root } = await this.cdp.send("DOM.getDocument", { depth: 0 });
    const controls = ':is(a[href],button,input,select,textarea,summary,[role="checkbox"],[role="radio"],[role="switch"],[role="tab"],[role="slider"],[role="combobox"])';
    const { nodeIds } = await this.cdp.send("DOM.querySelectorAll", {
      nodeId: root.nodeId,
      selector: `[data-cell] ${controls}, [data-cell] :has(${controls}), [data-cell] tr`,
    });
    for (const nodeId of nodeIds) await this.cdp.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: states });
    await this.call("idle");
  }
}

function readable(node) {
  const properties = Object.fromEntries((node?.properties ?? []).map((p) => [p.name, p.value.value]));
  return { role: node?.role?.value, name: (node?.name?.value ?? "").trim(), description: node?.description?.value ?? "", ...properties };
}
