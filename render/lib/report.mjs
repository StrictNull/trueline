// Collects what one component or address gave: findings, what was measured, and what could not be.
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

export const camel = (name) => name.replaceAll(/-(\w)/g, (_, c) => c.toUpperCase());
const list = (words) => (words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words.at(-1)}` : words.join());

/** Where each `data-slot` is written, so a finding points at the part and not only at the file. */
export function slots(app, components) {
  const found = new Map();
  for (const { path } of components) {
    const file = resolve(app, path);
    if (!existsSync(file)) continue;
    for (const [i, line] of readFileSync(file, "utf8").split("\n").entries()) {
      const at = /data-slot="([^"]+)"/.exec(line);
      if (at && !found.has(at[1])) found.set(at[1], { file: path, line: i + 1, column: at.index + 1 });
    }
  }
  return found;
}

/** The reason that somebody wrote in the page for leaving out a rule: `data-trueline-allow="contrast-text: The reason."` */
function allowed(at, rule) {
  for (const text of at?.allow ?? []) {
    const [rules, ...rest] = text.split(":");
    if (rules.split(/[\s,]+/).includes(rule)) return rest.join(":").trim();
  }
}

const channels = (hex) => [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));
const near = (a, b) => channels(a).every((v, i) => Math.abs(v - channels(b)[i]) <= 24);

export class Report {
  /** `order` are the modes as they were asked for. */
  constructor({ file, example, contract, places = new Map(), order = [] }) {
    Object.assign(this, { file, example, contract, places, order, drafts: new Map(), checks: {}, skipped: [], modes: new Set(), eye: new Set() });
  }

  count(check, n = 1) {
    this.checks[check] = (this.checks[check] ?? 0) + n;
  }

  skip(check, reason) {
    const same = this.skipped.find((s) => s.reason === reason);
    if (!same) this.skipped.push({ check, reason });
    else if (!same.check.split(", ").includes(check)) same.check += `, ${check}`;
  }

  /** Nothing of this component can be shown. `why` comes after "not tested, because". */
  broken(why, message) {
    this.add({ rule: "render-error", message });
    this.skip("everything", why);
  }

  /** What was not tested, or not for certain. */
  gaps() {
    const by = [...this.eye];
    const more = by.length > 3 ? `, and ${by.length - 3} more` : "";
    const reason = `Judge by eye, because the background is not even: ${by.slice(0, 3).join(", ")}${more}.`;
    return by.length ? [...this.skipped, { check: "contrast", reason }] : this.skipped;
  }

  /**
   * `at` is what `describe` gave, and `what` says more about it when there can be several defects in one place.
   * The same defect in several places becomes one finding. `colors` are the two that are too close, when it is about that.
   * `over` says that the second one was read from a picture or a gradient, where it is never quite the same.
   */
  add({ rule, level = "block", at, what, message, wcag, by = "agent", score = 0, colors, over, cell, mode, state }) {
    const reason = allowed(at, rule);
    if (reason?.length >= 3) return this.skip(rule, `An exception in the page: ${reason}`);
    if (reason !== undefined) message += ` The exception here has no reason. Write it as data-trueline-allow="${rule}: Why this is right."`;
    const file = at && !at.slot && cell && cell.example !== "default" ? this.example : this.file;
    const place = (at?.slot && this.places.get(at.slot)) || { file, line: 1, column: 1 };
    const label = this.label(at);
    const found = [at || !what ? label : null, what].filter(Boolean).join(": ");
    const same = [rule, level, place.file, at && (at.inside || !at.slot) ? at.like : label];
    const key = [...same, what].join("\n");
    const where = { props: cell?.props ?? {}, example: cell?.example, mode, state, colors, label, found, message, wcag, score };
    const draft = this.drafts.get(key);
    if (draft) draft.where.push(where);
    else this.drafts.set(key, { rule, level, ...place, by, over: over && [...same, colors[0]].join("\n"), where: [where] });
  }

  label(at) {
    if (!at) return this.contract?.name ?? this.file;
    if (at.slot && !at.inside) return at.slot;
    const text = at.text ? ` ${JSON.stringify(at.text)}` : "";
    const around = at.slot ?? at.part;
    return around ? `<${at.tag}>${text} in ${around}` : `<${at.tag}>${text}`;
  }

  /** For what people have to look at themselves, where "button-label" does not say which one. */
  spot(at) {
    const label = this.label(at);
    const text = JSON.stringify(at.text ?? "");
    return at.text && !label.includes(text) ? `${label} ${text}` : label;
  }

  /** " Seen with variant ghost, when hovered, in dark mode." Left out when it happens everywhere. */
  seen(wheres) {
    const parts = [];
    const of = (key) => [...new Set(wheres.map((w) => w[key]).filter(Boolean))];
    const plain = wheres.some((w) => w.example === "default" && !Object.keys(w.props).length);
    if (!plain) {
      for (const [name, prop] of Object.entries(this.contract?.props ?? {})) {
        const values = [...new Set(wheres.map((w) => w.props[camel(name)] ?? prop.default))];
        const usual = values.length === 1 && values[0] === prop.default;
        if (prop.values && values.length < prop.values.length && !usual) parts.push(`${name} ${list(values)}`);
        if (prop.type === "boolean" && values.length === 1 && values[0] === true) parts.push(name);
      }
      const examples = of("example").filter((e) => e !== "default");
      if (!wheres.some((w) => w.example === "default") && examples.length) parts.push(`the example ${list(examples)}`);
    }
    const states = of("state");
    const modes = of("mode");
    const text = [
      parts.length && `with ${list(parts)}`,
      states.length && !wheres.some((w) => !w.state) && `when ${list(states.map((s) => (s === "hover" ? "hovered" : s)))}`,
      // `light` is the page as it is, and `light-theme` the other look of a design that starts dark.
      modes.length && !modes.includes("light") && `in ${list(modes.map((m) => m.replaceAll("-", " ")))} mode`.replace("theme mode", "theme"),
    ].filter(Boolean);
    return text.length ? ` Seen ${text.join(", ")}.` : "";
  }

  findings() {
    // Several pages work at the same time, and the report may not depend on which one is ready first.
    const states = this.contract?.states ?? [];
    const place = (w) => [this.order.indexOf(w.mode), states.indexOf(w.state)];
    const byPlace = (a, b) => place(a)[0] - place(b)[0] || place(a)[1] - place(b)[1];
    const sorted = [...this.drafts.values()].map((d) => ({ ...d, where: d.where.toSorted(byPlace) }))
      .sort((a, b) => byPlace(a.where[0], b.where[0]) || a.rule.localeCompare(b.rule));
    const joined = [];
    for (const d of sorted) {
      const known = d.over && joined.find((o) => o.over === d.over && near(o.where[0].colors[1], d.where[0].colors[1]));
      if (known) known.where.push(...d.where);
      else joined.push(d);
    }
    return joined.map(({ rule, level, file, line, column, by, where }) => {
      // The worst place says how bad it is.
      const { message, wcag } = where.reduce((a, b) => (b.score < a.score ? b : a));
      const more = new Set(where.map((w) => w.label)).size - 1;
      return {
        rule,
        level,
        status: "new",
        file,
        line,
        column,
        found: where[0].found,
        message: message + (more ? ` The same for ${more} more like it.` : "") + this.seen(where),
        ...(wcag && { wcag }),
        fix: { by },
        // Left out when it does not depend on one.
        ...(where.every((w) => w.mode) && { modes: [...new Set(where.map((w) => w.mode))] }),
        // Only when it is about colours everywhere.
        ...(where.every((w) => w.colors) && { colors: [...new Set(where.map((w) => w.colors.join(" ")))].map((c) => c.split(" ")) }),
      };
    });
  }
}

/** Every combination, the ones closest to the default first. Text and numbers keep the values of the example. */
export function combinations(props = {}) {
  let out = [{}];
  for (const [name, prop] of Object.entries(props)) {
    const values = prop.values ?? (prop.type === "boolean" ? [false, true] : []);
    const others = values.filter((v) => v !== (prop.default ?? values[0]));
    out = out.flatMap((c) => [c, ...others.map((v) => ({ ...c, [camel(name)]: v }))]);
  }
  return out.sort((a, b) => Object.keys(a).length - Object.keys(b).length);
}
