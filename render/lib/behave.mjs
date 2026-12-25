// What happens when keys are pressed: the contract's keys, focus, and the states that block or explain.
const number = (values) => Number(values.split("|").find((v) => v !== "" && !Number.isNaN(Number(v))));
const LAYERS = ["dialog", "alertdialog", "menu", "tooltip", "listbox"];
const LIVE = ["status", "alert"];
/** Whether there is something to open first. */
export const opens = ({ accessibility: { role, keys = {} } }) => LAYERS.includes(role) || Object.values(keys).some((a) => a === "open" || a === "close");
const grew = (a, b) => b.length > a.length;
const STATE = ["checked", "pressed", "selected", "expanded", "values", "popups"];
const changed = (a, b, keys = STATE) => keys.some((k) => a[k] !== b[k]);

/** What each word in a contract looks like from outside. `a` is before the key, `b` after it. */
const EFFECTS = {
  activate: (a, b) => b.clicks > a.clicks || grew(b.popups, a.popups),
  toggle: (a, b) => changed(a, b, ["checked", "pressed", "selected", "expanded", "popups"]),
  open: (a, b) => grew(a.popups, b.popups) || grew(a.expanded, b.expanded),
  close: (a, b) => grew(b.popups, a.popups) || grew(b.expanded, a.expanded),
  // From the last one to the first is fine too.
  next: async (a, b, stage) => (a.focus !== b.focus ? (await stage.call("follows", a.focus, b.focus)) || edge(b.focus, stage, "at", 0) : changed(a, b)),
  previous: async (a, b, stage) => (a.focus !== b.focus ? (await stage.call("follows", b.focus, a.focus)) || edge(b.focus, stage, "at", -1) : changed(a, b)),
  first: async (a, b, stage) => (a.focus !== b.focus ? edge(b.focus, stage, "at", 0) : number(b.values) < number(a.values)),
  last: async (a, b, stage) => (a.focus !== b.focus ? edge(b.focus, stage, "at", -1) : number(b.values) > number(a.values)),
  select: (a, b) => changed(a, b, ["checked", "pressed", "selected", "values"]) || (b.clicks > a.clicks && grew(b.popups, a.popups)) || on(b),
  increase: (a, b) => number(b.values) > number(a.values),
  decrease: (a, b) => number(b.values) < number(a.values),
};
const DOES = {
  activate: "activates it", toggle: "turns it on or off", open: "opens it", close: "closes it", next: "moves to the next one", previous: "moves to the previous one",
  first: "moves to the first one", last: "moves to the last one", select: "chooses it", increase: "makes the value higher", decrease: "makes the value lower",
};
/** What has to happen first, so that there is something to go back from. */
const BEFORE = { previous: ["next"], first: ["next", "next"], decrease: ["increase"], select: ["next"] };

const on = (s) => [s.checked, s.selected].some((list) => list.split(",").includes(String(s.focus)));
async function edge(ref, stage, method, index) {
  const peers = await stage.call("peers", ref);
  return [peers, peers.filter((p) => !p.off)].some((list) => list[method](index)?.ref === ref);
}

export class Behaviour {
  constructor(stage, report, contract, examples) {
    Object.assign(this, { stage, report, contract, examples });
    this.needs = contract.accessibility;
    this.keys = Object.entries(this.needs.keys ?? {});
  }

  /** Shows one example alone and finds the control a person starts with. `null` when there is none. */
  async start(props = {}, example = "default") {
    this.cell = { example, props };
    const crashes = await this.stage.mount([this.cell]);
    if (crashes.length) return null;
    const stops = await this.stage.call("stops");
    const roots = this.needs.role === "none" ? [] : await this.stage.withRole(this.needs.role);
    const own = roots.find((r) => stops.includes(r.ref))?.ref;
    this.subject = own ?? (await this.stage.call("beginning", this.contract.name, stops, roots[0]?.ref ?? -1)) ?? null;
    return this.subject;
  }

  /** Shows one example and opens it the way a person would. Remembers what worked. */
  async startOpen(props = {}, example = "default") {
    const { stage, report } = this;
    // Some things only open on a small screen, such as a menu that is always there on a large one.
    if (report.narrow && stage.width > 640) await stage.size(390, 800);
    const attempt = async () => (await this.start(props, example)) !== null && (await this.open());
    if (await attempt()) return true;
    if (stage.width < 640) return false;
    await stage.size(390, 800);
    const opened = await attempt();
    if (opened) report.narrow = true;
    else await stage.size();
    return opened;
  }

  async open() {
    const { stage, subject, report } = this;
    const opener = this.keys.find(([, action]) => action === "open")?.[0];
    const ways = {
      focus: () => {},
      Enter: () => stage.press("Enter"),
      ...(opener && { [opener]: () => stage.press(opener) }),
      click: () => stage.click(subject),
      point: () => stage.point(subject),
    };
    let now = await stage.snapshot();
    if (now.popups) return true;
    await stage.focus(subject);
    for (const [name, act] of Object.entries(ways)) {
      if (report.how && report.how !== name) continue;
      await act();
      now = await stage.call("settle", now, name === "point" ? 1200 : name === "focus" ? 100 : 300);
      if (now.popups) return (report.how = name), true;
    }
    return false;
  }

  async role() {
    const { stage, report, contract } = this;
    const { role, name } = this.needs;
    if (role === "none") return;
    await this.start();
    const find = async () => {
      const list = await stage.withRole(role);
      // Text that is read out by itself needs no other name.
      return LIVE.includes(role) ? (list.length ? list.map((f) => ({ ...f, name: f.name || "text" })) : stage.call("live", contract.name)) : list;
    };
    let found = await find();
    if (!found.length && (opens(contract) ? await this.startOpen() : false)) found = await find();
    report.count("role");
    if (!found.length) {
      const popup = (await stage.call("popups"))[0];
      const is = popup === undefined ? null : (await stage.accessible(popup)).role;
      return report.add({
        rule: "contract-role", wcag: "4.1.2 A", mode: stage.current,
        message: `The contract says the role is ${role}, and the browser finds none${is ? `. What opens has the role ${is}` : ", also not after pressing the control"}.`,
      });
    }
    this.roots = found;
    if (name?.required) await this.names(found);
  }

  async names(found) {
    this.report.count("name", found.length);
    for (const { ref, name } of found.filter((f) => !f.name)) {
      const at = await this.stage.call("describe", ref);
      this.report.add({
        rule: "control-name", at, wcag: "4.1.2 A", cell: this.cells?.[at.cell] ?? this.cell, mode: this.stage.current,
        message: `Has no name, so a screen reader only says "${this.needs.role}".${this.needs.name.from ? ` The contract takes the name from the ${this.needs.name.from}.` : ""}`,
      });
    }
  }

  /** The same for every option, on one page. */
  async allNames(cells) {
    if (["none", ...LIVE].includes(this.needs.role) || !this.needs.name?.required) return;
    this.cells = cells;
    await this.stage.mount(cells);
    await this.names(await this.stage.withRole(this.needs.role));
    this.cells = undefined;
  }

  async contractKeys() {
    const { stage, report } = this;
    // Ways in are tried first, because the way out of an inner layer needs one.
    const keys = [...this.keys].sort(([, a], [, b]) => Number(b === "open") - Number(a === "open"));
    for (const [key, action] of keys) {
      let tried = false;
      let works = false;
      for (const example of this.examples) {
        for await (const ready of this.situations(action, key, example)) {
          tried = true;
          works = await this.does(key, action, ready);
          if (works) break;
        }
        if (works || (tried && example === "default")) break;
      }
      if (!tried) {
        report.skip("keys", action === "close" ? `${key}: nothing in the examples could be opened.` : `${key}: no example has something that can get focus.`);
        continue;
      }
      report.count("keys");
      if (!works) {
        report.add({
          rule: "contract-keys", what: `${key}: ${action}`, wcag: "2.1.1 A", mode: stage.current,
          message: `Pressing ${key} does nothing that can be seen. The contract says it ${DOES[action]}.`,
        });
      }
    }
  }

  async does(key, action, { walk = 0 }) {
    const forward = this.keys.find(([, a]) => a === "next")?.[0];
    for (let step = 0; step <= walk; step++) {
      const { before, after } = await this.stage.watch(() => this.stage.press(key), walk ? 150 : 300);
      if (await EFFECTS[action](before, after, this.stage)) {
        if (action === "open" && before.popups) this.inner = { key, step };
        return true;
      }
      if (step < walk && forward) await this.stage.watch(() => this.stage.press(forward), 150);
    }
    return false;
  }

  /** The places a key can be meant for, the likely one first. */
  async *situations(action, key, example) {
    const { stage } = this;
    const forward = (a) => this.keys.find(([k, x]) => x === a && k !== key)?.[0];
    const prepare = async () => {
      for (const step of BEFORE[action] ?? []) if (forward(step)) await stage.watch(() => stage.press(forward(step)));
    };
    if ((await this.start({}, example)) === null) return;
    if (action !== "close") {
      if (await stage.focus(this.subject)) {
        await prepare();
        yield {};
      }
    }
    if (!opens(this.contract)) return;
    if (!(await this.startOpen({}, example))) return;
    await prepare();
    yield {};
    if (action === "close" && this.inner) {
      await this.startOpen({}, example);
      const next = forward("next");
      for (let i = 0; i < this.inner.step; i++) await stage.watch(() => stage.press(next), 150);
      await stage.watch(() => stage.press(this.inner.key));
      yield {};
    }
    await this.startOpen({}, example);
    if (action === "open") return yield { walk: 6 };
    const popup = (await stage.snapshot()).popups.split(",")[0];
    const [inside] = popup ? await stage.call("stops", Number(popup)) : [];
    if (inside === undefined) return;
    await stage.focus(inside);
    await prepare();
    yield {};
  }

  /** Focus comes in from the page before it and goes out to the page after it, in both directions. */
  async passage() {
    const { stage, report } = this;
    if ((await this.start()) === null) return;
    const limit = (await stage.call("stops")).length + 6;
    for (const [from, to, key] of [["before", "after", "Tab"], ["after", "before", "Shift+Tab"]]) {
      await stage.call("focusMarker", from);
      const seen = [];
      let out = false;
      while (!out && seen.length < limit) {
        await stage.press(key);
        await stage.call("idle");
        out = (await stage.call("marker")) === to;
        seen.push(await stage.call("active"));
      }
      report.count("focus-order", seen.length);
      if (!out) {
        const at = seen.at(-1) >= 0 ? await stage.call("describe", seen.at(-1)) : null;
        report.add({ rule: "focus-trap", at, wcag: "2.1.2 A", mode: stage.current, message: `Focus goes in and does not come out again with ${key}.` });
      }
    }
  }

  /** What the contract says about focus in something that opens. */
  async layer() {
    const { stage, report } = this;
    const { focus = {}, "page-behind": behind } = this.needs;
    if (!opens(this.contract) || !(await this.startOpen())) return;
    const popup = Number((await stage.snapshot()).popups.split(",")[0]);
    const add = (rule, message, wcag = "2.4.3 A") => report.add({ rule, wcag, mode: stage.current, message });
    // The browser's own dialog lets focus go to the browser and back, which leaves nothing on the page with focus.
    const within = async () => {
      const active = await stage.call("active");
      return active < 0 || (await stage.call("guarded")) || stage.call("inside", active, popup);
    };

    if (focus["starts-on"]) {
      report.count("focus-order");
      if ((await stage.call("active")) < 0 || !(await within())) add("focus-start", "Focus stays outside when it opens, so the keyboard cannot get to what is in it. Move focus inside.");
    }
    if (behind?.readable === false) {
      report.count("page-behind");
      if (await stage.behind()) add("page-behind", "Screen readers can still read the page behind it. Hide that page while this is open.", "1.3.1 A");
    }
    if (focus["stays-inside"]) {
      const stops = (await stage.call("stops", popup)).length;
      for (const key of ["Tab", "Shift+Tab"]) {
        for (let i = 0; i < stops + 2; i++) {
          await stage.press(key);
          await stage.call("idle");
          report.count("focus-order");
          if (await within()) continue;
          add("focus-inside", `Focus leaves it with ${key} while it is still open. Keep focus inside until it closes.`);
          return;
        }
      }
    }
    if (focus["returns-to"]) {
      if (!(await this.startOpen())) return;
      const { after } = await stage.watch(() => stage.press("Escape"));
      if (after.popups) return;
      report.count("focus-order");
      if ((await stage.call("active")) !== this.subject) add("focus-return", "Focus does not go back to the control that opened it after Escape. People lose their place.");
    }
  }

  /** The presses that do something in the normal state must do nothing in this one. */
  async blocked(prop, props) {
    const { stage, report } = this;
    const keys = this.keys.filter(([, a]) => ["activate", "toggle", "open", "select", "increase"].includes(a)).slice(0, 2);
    const acts = {
      ...(prop !== "read-only" && {
        "A click": (ref) => stage.click(ref),
        ...Object.fromEntries(keys.map(([key]) => [`Pressing ${key}`, () => stage.press(key)])),
      }),
      Typing: () => stage.press("1"),
    };
    let tested = 0;
    for (const [name, act] of Object.entries(acts)) {
      if ((await this.start()) === null) break;
      // Pressing what is on already changes nothing, so take one that is off.
      const ref = (await stage.call("choices"))[0] ?? this.subject;
      const at = await stage.call("describe", ref);
      const own = report.label(at) === this.contract.name;
      if (name === "Typing" && !["input", "textarea"].includes(at.tag)) continue;
      const path = await stage.call("path", ref);
      await stage.focus(ref);
      const usual = await stage.watch(() => act(ref));
      // A handler on the box around the control also hears presses that do nothing.
      const works = changed(usual.before, usual.after) ? changed : (a, b) => own && b.calls > a.calls;
      if (!works(usual.before, usual.after)) continue;
      await this.start(props);
      const same = await stage.call("at", path);
      if (same < 0) continue;
      const focused = await stage.focus(same);
      // What cannot get focus cannot be used with a keyboard.
      if (!focused && name !== "A click") {
        tested++;
        continue;
      }
      const { before, after } = await stage.watch(() => act(same));
      tested++;
      if (works(before, after)) {
        report.add({
          rule: `${prop}-state`, what: `${prop}: ${name}`, wcag: "4.1.2 A", mode: stage.current,
          message: `${name} still works while it is ${prop}. ${name === "Typing" ? "Pass the state on to the field." : "Ignore every way to activate it."}`,
        });
      }
    }
    if (tested) report.count(`${prop}-state`, tested);
    else if (prop !== "read-only") report.skip(`${prop}-state`, "Nothing that can be seen happens when it is pressed in the example, so there is nothing to block.");
  }

  async disabled() {
    await this.blocked("disabled", { disabled: true });
    const ref = await this.start();
    if (ref === null) return;
    const path = await this.stage.call("path", ref);
    await this.start({ disabled: true });
    const same = await this.stage.call("at", path);
    if (same < 0) return;
    if (!(await this.stage.accessible(same)).disabled) {
      this.report.add({
        rule: "disabled-state", what: "disabled: not announced", wcag: "4.1.2 A", mode: this.stage.current,
        message: "Screen readers do not hear that it is disabled. Pass the state on to the control.",
      });
    }
  }

  async loading() {
    const { stage, report } = this;
    const rules = this.needs.loading;
    const ref = await this.start();
    if (ref === null) return;
    const path = await stage.call("path", ref);
    const usual = { ...(await stage.accessible(ref)), ...(await stage.call("box", ref)) };
    await stage.focus(ref);
    await stage.page.evaluate((cell) => window.trueline.update([cell]), { example: "default", props: { loading: true } });
    await stage.call("idle");
    const same = await stage.call("at", path);
    const add = (what, message, wcag = "4.1.2 A") => report.add({ rule: "loading-state", what: `loading: ${what}`, wcag, mode: stage.current, message });
    if (same < 0) return add("replaced", "The control is gone while it is loading, so focus is lost.");
    const now = { ...(await stage.accessible(same)), ...(await stage.call("box", same)) };
    report.count("loading-state", 4);
    if (Math.abs(now.width - usual.width) > 1 || Math.abs(now.height - usual.height) > 1) {
      add("size", `Changes from ${Math.round(usual.width)} by ${Math.round(usual.height)} px to ${Math.round(now.width)} by ${Math.round(now.height)} px. Keep the size, so nothing jumps.`, undefined);
    }
    if (rules["keeps-name"] && now.name !== usual.name) add("name", `The name changes from "${usual.name}" to "${now.name}". Keep it.`);
    if (rules["keeps-focus"] && (await stage.call("active")) !== same) add("focus", "Loses focus when loading starts, so people lose their place.", "2.4.3 A");
    if (rules.announce === "busy" && !now.busy) add("busy", "Screen readers do not hear that it is busy.", "4.1.3 AA");
    if (rules["blocks-activation"]) await this.blocked("loading", { loading: true });
  }

  /** Looks for it in every example, because the words of an error belong to the product. */
  async invalid() {
    const { stage, report, contract } = this;
    if (!contract.states.includes("invalid") && !contract.parts.error) return;
    await stage.mount(this.examples.map((example) => ({ example, props: {} })));
    const fields = await stage.call("invalid");
    if (!fields.length) return report.skip("invalid-state", "No example shows it.");
    report.count("invalid-state", fields.length);
    for (const { el } of fields.filter((f) => !f.text)) {
      const at = await stage.call("describe", el);
      report.add({
        rule: "invalid-state", at, wcag: "3.3.1 A", cell: { example: this.examples[at.cell], props: {} }, mode: stage.current,
        message: "Is marked as wrong, but no visible text is connected to it that says what is wrong.",
      });
    }
  }

  async run(cells) {
    await this.role();
    await this.allNames(cells);
    await this.contractKeys();
    await this.passage();
    await this.layer();
    if (this.contract.props.disabled) await this.disabled();
    if (this.contract.props["read-only"]) await this.blocked("read-only", { readOnly: true });
    if (this.contract.props.loading && this.needs.loading) await this.loading();
    await this.invalid();
  }
}
