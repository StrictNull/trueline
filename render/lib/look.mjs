// What can be measured without pressing anything: contrast, sizes, focus rings, layout.
import { against, difference, shows } from "./png.mjs";

const PROPERTIES = ["color", "border", "background"];

/** The rules of axe that Trueline has a name for. The rest keep the name `axe`. */
const RULES = {
  "color-contrast": "contrast-text",
  "button-name": "control-name", "link-name": "control-name", "input-button-name": "control-name", "aria-command-name": "control-name",
  "aria-toggle-field-name": "control-name", "aria-dialog-name": "control-name", "aria-tooltip-name": "control-name", "summary-name": "control-name",
  label: "field-label", "select-name": "field-label", "aria-input-field-name": "field-label",
  "image-alt": "image-alt", "svg-img-alt": "image-alt", "role-img-alt": "image-alt", "input-image-alt": "image-alt",
};

/** `wcag143` and `wcag2aa` give "1.4.3 AA". */
export function criteria(tags) {
  const level = tags.some((t) => /^wcag\d+aa$/.test(t)) ? "AA" : "A";
  return tags.map((t) => /^wcag(\d)(\d)(\d+)$/.exec(t)).filter(Boolean).map((m) => `${m.slice(1).join(".")} ${level}`).join(", ");
}

export async function axe(stage, report, { cells, opened = false, rules, state }) {
  const { passes, unsure, violations } = await stage.call("axe", { rules, opened });
  report.count(rules ? "contrast" : "axe", passes + violations.length);
  // With forced colours the browser puts a plate of its own behind text, so a picture of that says nothing.
  for (const ref of stage.current === "forced-colors" ? [] : unsure) await behind(stage, report, ref, { cells, state });
  for (const v of violations) {
    const at = await stage.call("describe", v.el);
    const rule = RULES[v.id] ?? "axe";
    const d = v.data;
    const measured = rule === "contrast-text" && d?.fgColor;
    report.add({
      rule,
      at,
      what: measured ? `${d.fgColor} on ${d.bgColor}` : rule === "axe" ? v.id : undefined,
      message: measured
        ? `Text contrast is ${floor(d.contrastRatio)}:1 and needs ${d.expectedContrastRatio.replace(":1", "")}:1.`
        : `${v.help}.${v.why ? ` ${v.why.replace(/\.?$/, ".")}` : ""}`,
      wcag: criteria(v.tags),
      by: measured ? "person" : "agent",
      score: measured ? d.contrastRatio : 0,
      colors: measured && [d.fgColor, d.bgColor],
      cell: cells[at.cell],
      mode: stage.current,
      state,
    });
  }
}

const floor = (n) => (Math.floor(n * 100) / 100).toFixed(2).replace(/\.?0+$/, "");

/** Measures text on a picture, a gradient or another element from what the screen shows behind it. */
async function behind(stage, report, ref, { cells, state }) {
  const text = await stage.call("hideText", ref);
  if (!text) return;
  const image = await stage.picture(text.frame);
  await stage.call("unhide");
  const { weakest, middle, ink, on } = against(image, text.ink, text.opacity);
  report.count("contrast");
  if (weakest >= text.min) return;
  const at = await stage.call("describe", ref);
  if (middle >= text.min) return report.eye.add(report.spot(at));
  contrast(stage, report, at, { ink, on, ratio: middle, min: text.min, over: true }, { cells, state, rule: "contrast-text", wcag: "1.4.3 AA", what: "Text contrast" });
}

/** Something drawn on top, or behind without being a parent, makes the calculation wrong. The screen decides. */
const confirmed = async (stage, m, share) => shows(await stage.picture(await stage.call("frame", m.el, 3)), m.rgb, share);

function contrast(stage, report, at, m, { cells, state, rule, wcag, what }) {
  if (m.ratio >= m.min) return;
  report.add({
    rule, wcag, at, by: "person", score: m.ratio, cell: cells[at.cell], mode: stage.current, state,
    what: `${m.ink} on ${m.on}`,
    colors: [m.ink, m.on],
    over: m.over,
    message: `${what} is ${floor(m.ratio)}:1 and needs ${m.min}:1.`,
  });
}

/** What the contract says about contrast, without the text, which axe measures. */
export function pairs({ name, tokens, accessibility }) {
  return (accessibility.contrast ?? []).flatMap(({ part: path, on, min, states = ["rest"] }) => {
    const [part, wanted] = path.split(".");
    if (path === "focus-ring" || !tokens[part]) return [];
    const property = wanted ?? PROPERTIES.find((p) => tokens[part][p]);
    if (!PROPERTIES.includes(property)) return [];
    return [{ slot: part === "root" ? name : `${name}-${part}`, property, min, states, inside: on.split(".")[0] === part }];
  });
}

/** Icons, control edges and other marks that are not text. */
export async function marks(stage, report, contract, { cells, state }) {
  const wanted = pairs(contract)
    .filter((p) => !state || p.states.includes(state))
    .map((p) => (state ? { ...p, states: ["rest", ...p.states] } : p));
  const listed = await stage.call("marks", wanted);
  const all = [...listed, ...(await stage.call("icons")).filter((i) => !listed.some((m) => m.el === i.el)).map((i) => ({ ...i, min: 3 }))];
  report.count("contrast", all.length);
  const seen = new Set();
  for (const m of all.filter((m) => m.ratio < m.min)) {
    const at = await stage.call("describe", m.el);
    const key = `${report.label(at)} ${m.ink} ${m.on}`;
    if (!seen.has(key) && !(await confirmed(stage, m, at.tag === "svg" ? 0.35 : 0.03))) {
      report.eye.add(report.spot(at));
      continue;
    }
    seen.add(key);
    contrast(stage, report, at, m, { cells, state, rule: "contrast-ui", wcag: "1.4.11 AA", what: "Contrast with what is around it" });
  }
}

export async function targets(stage, report, { cells, strict }) {
  const { tested, small } = await stage.call("targets", 24);
  report.count("target-size", tested);
  for (const { el, width, height, crowded } of small) {
    if (!strict && !crowded) continue;
    const at = await stage.call("describe", el);
    report.add({
      rule: "target-size",
      level: crowded ? "block" : "warn",
      at,
      wcag: "2.5.8 AA",
      cell: cells[at.cell],
      mode: stage.current,
      message: `The area that can be pressed is ${width} by ${height} px and needs 24 by 24. ${
        crowded ? "Make it larger, or move the controls around it further away." : "It only passes where there is enough empty space around it. Make it larger, or give it an invisible area to press."
      }`,
    });
  }
}

/** The contract's own promise for fingers. Text makes a control wide, so only its height is judged. */
export async function touch(stage, report, { cells }) {
  const { tested, small } = await stage.call("targets", 44);
  report.count("touch-size", tested);
  for (const { el, height } of small.filter((s) => s.height < 44 && !s.fills)) {
    const at = await stage.call("describe", el);
    const part = report.contract?.tokens?.[at.slot?.slice(report.contract.name.length + 1)];
    if (["height", "min-height", "size"].some((k) => part?.[k] === "size.target.min")) {
      report.skip("target-size", `The contract asks for no more than the smallest size for ${at.slot}, also on a touch screen.`);
      continue;
    }
    report.add({
      rule: "target-size", level: "warn", at, what: "touch", wcag: "2.5.5 AAA", cell: cells[at.cell],
      message: `On a touch screen the area that can be pressed is ${height} px high. The contract asks for 44.`,
    });
  }
}

const TYPED = new Set(["input", "textarea"]);

const THICK = 24;
/** Of the element and the boxes around it, the one where the most happened. */
export const clearest = (list) => list.reduce((a, b) => ((b.thick - a.thick || b.clear - a.clear || b.changed - a.changed) > 0 ? b : a));

/** `d` is what the screen shows with focus and not without, so it does not matter how the mark is made. */
export async function judge(stage, report, ref, d, { cells, strict = true, state }) {
  report.count("focus-visible");
  if (d.thick >= THICK) return;
  const at = await stage.call("describe", ref);
  const add = (more) => report.add({ rule: "focus-visible", at, wcag: "2.4.7 AA", cell: cells[at.cell], mode: stage.current, state, ...more });
  if (d.changed < 8) {
    const typed = TYPED.has(at.tag);
    return add({
      level: typed ? "warn" : "block",
      message: `Nothing changes on the screen when it gets keyboard focus.${typed ? " Only the text cursor shows where you are." : ""} Add a ring of at least 2 px.`,
    });
  }
  // Next to a thin line there can be a ring that is wide enough and too faint. Then its colour is the problem.
  if (d.clear >= THICK && d.faint < THICK) {
    return add({ level: strict ? "block" : "warn", wcag: "2.4.13 AAA", message: "The mark for keyboard focus is 1 px thick. Make it at least 2 px, so people notice where it goes." });
  }
  const contrast = d.ring ?? d.best;
  add({ wcag: "1.4.11 AA", score: contrast, colors: d.colors, message: `The mark for keyboard focus differs ${floor(contrast)}:1 from what was there before and needs 3:1.` });
}

export async function rings(stage, report, refs, options) {
  for (const ref of refs) {
    const seen = [];
    // The mark may be on a box around the control, such as a card that can be chosen.
    for (let up = 0; up < 4; up++) {
      await stage.call("blur");
      const frame = await stage.call("around", ref, up);
      if (!frame) {
        // A link that jumps over the menu may wait outside the screen, but has to come in with focus.
        if (up || !(await stage.focus(ref)) || (await stage.call("around", ref, 0))) break;
        const at = await stage.call("describe", ref);
        report.add({
          rule: "focus-visible", at, wcag: "2.4.7 AA", cell: options.cells[at.cell], mode: stage.current,
          message: "Gets keyboard focus outside the screen, where nobody sees it.",
        });
        break;
      }
      const before = await stage.picture(frame);
      if (!(await stage.focus(ref))) break;
      await stage.call("idle");
      // Scrolls it back into view. The place on the page stays the one from before.
      await stage.call("around", ref, up);
      seen.push(difference(before, await stage.picture(frame)));
      if (seen.at(-1).thick >= THICK) break;
    }
    if (seen.length) await judge(stage, report, ref, clearest(seen), options);
  }
}

const SPACING =
  "*{line-height:1.5!important;letter-spacing:.12em!important;word-spacing:.16em!important}p{margin-bottom:2em!important}";
const SITUATIONS = [
  { rule: "reflow", wcag: "1.4.10 AA", at: "on a screen 320 px wide", size: [320, 640] },
  { rule: "zoom", wcag: "1.4.4 AA", at: "at 200% zoom", size: [640, 400] },
  { rule: "text-spacing", wcag: "1.4.12 AA", at: "with wider text spacing", spacing: true },
];

/** Controls that a bar lies on when they get focus. On a small screen the same bar takes more of the room. */
export async function covered(stage, report, refs) {
  const known = new Set();
  for (const { at: when, size } of [{ at: "" }, SITUATIONS.find((s) => s.rule === "zoom")]) {
    if (size) await stage.size(...size);
    for (const [ref, by] of await stage.call("covered", refs)) {
      if (known.has(ref)) continue;
      known.add(ref);
      const [at, bar] = [await stage.call("describe", ref), report.label(await stage.call("describe", by))];
      report.add({
        rule: "focus-visible", at, what: "covered", wcag: "2.4.11 AA", mode: stage.current,
        message: `${bar} lies on top of it when it gets keyboard focus${when && ` ${when}`}, so nobody sees where focus is. Give the page a \`scroll-padding\` as high as that bar.`,
      });
    }
    if (size) await stage.size();
  }
}

const LAYOUT = {
  sideways: (at, by) => `Reaches ${by} px past the side ${at}, so people have to scroll sideways to read.`,
  cut: (at) => `Text is cut off ${at}. Let the box grow with its text.`,
  shortened: (at) => `Text is shortened ${at} and cannot be read in full. Let it wrap.`,
  "sticks-out": (at, by) => `Text sticks out of its control by ${by} px ${at}. Let the control grow with its text.`,
  overlaps: (at) => `Text overlaps something else ${at}.`,
  unreachable: (at) => `Cannot be reached by scrolling ${at}. Let the layer scroll inside.`,
};

/** `show` puts everything on the page again, because a component may measure itself when it opens. */
export async function layout(stage, report, { cells, show, opened = false }) {
  const look = async () => {
    const issues = await stage.call("layout", opened);
    if (opened) for (const el of await stage.call("unreachable")) issues.push({ kind: "unreachable", el, by: 0 });
    const out = [];
    for (const issue of issues) {
      const at = await stage.call("describe", issue.el);
      out.push({ ...issue, at, key: `${issue.kind} ${report.label(at)} ${at.text} ${at.cell}` });
    }
    return out;
  };
  const add = (issue, { rule, wcag, at }) =>
    report.add({
      rule, wcag, at: issue.at, cell: cells[issue.at.cell], mode: stage.current,
      level: issue.kind === "shortened" ? "warn" : "block",
      what: issue.kind,
      message: LAYOUT[issue.kind](at, issue.by),
    });
  await show();
  const before = await look();
  // Most of it is how the page is meant to look. Something that is wider than a large screen is not, when people can scroll there.
  for (const issue of before.filter((i) => i.kind === "sideways" && !i.fixed)) add(issue, { ...SITUATIONS[0], at: `on a screen ${stage.width} px wide` });
  const usual = new Set(before.filter((i) => i.kind !== "cut").map((i) => i.key));
  for (const { rule, wcag, at: when, size, spacing } of SITUATIONS) {
    if (size) await stage.size(...size);
    const style = spacing && (await stage.page.addStyleTag({ content: SPACING }));
    await show();
    for (const issue of (await look()).filter((i) => !usual.has(i.key))) {
      // Once is enough: what does not fit here will not fit in the next situation.
      usual.add(issue.key);
      add(issue, { rule, wcag, at: when });
    }
    await style?.evaluate((el) => el.remove());
    if (size) await stage.size();
    report.count(rule);
  }
}
