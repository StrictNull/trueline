// Everything that is tested for one component, as jobs that can run next to each other.
import { Behaviour, opens } from "./behave.mjs";
import { axe, clearest, judge, layout, marks, rings, targets, touch } from "./look.mjs";
import { difference, ratio } from "./png.mjs";
import { combinations } from "./report.mjs";

const MOST = 120;
const MOST_OPEN = 12;
/** These change little, so the default and one option at a time say enough. */
const SUBTLE = new Set(["more-contrast", "compact"]);
/** Controls that have an edge of their own. Text says enough about where a button is. */
const EDGED = ["button", "checkbox", "switch", "textbox", "combobox", "spinbutton", "radiogroup"];

export function jobs(component, report, modes) {
  const { contract } = component;
  // `open` is tested by opening it. Several open layers on one page would cover each other.
  const { open: _, ...props } = contract.props;
  const every = combinations(props);
  const cells = (list) => list.map((props) => ({ example: "default", props }));
  const grid = every.slice(0, MOST);
  const single = every.filter((props) => Object.keys(props).length < 2);
  report.combinations = { tested: grid.length, total: every.length };
  if (grid.length < every.length) {
    const from = Object.keys(every[MOST]).length;
    report.combinations.leftOut = `${every.length - grid.length} combinations, all with ${from} or more options changed at once.`;
  }

  const job = (name, work) => ({
    name: `${component.name}: ${name}`,
    async run(stage) {
      const examples = await stage.load(component);
      const extra = examples.filter((e) => e !== "default").map((example) => ({ example, props: {} }));
      report.examples = examples.length;
      await work(stage, { extra, few: [...cells(single), ...extra], examples: ["default", ...extra.map((e) => e.example)] });
    },
  });
  const show = async (stage, list, options) => {
    for (const { cell, error } of await stage.mount(list, options)) {
      report.add({ rule: "render-error", cell: list[cell], mode: stage.current, message: `The example stops with an error: ${error}` });
    }
  };
  /** Opened, for the parts that are not on the page before. */
  const open = async (stage, { props }) => {
    const b = new Behaviour(stage, report, contract, ["default"]);
    if (await b.startOpen(props)) return true;
    // With an option such as `disabled` it is right that nothing opens.
    if (!Object.keys(props).length) report.skip("open", "The control in the example opens nothing, so what is inside was not tested.");
    return false;
  };

  const look = (mode, all) =>
    job(mode, async (stage, { few, extra }) => {
      await stage.set(mode);
      report.modes.add(mode);
      const list = all ? [...cells(grid), ...extra] : few;
      await show(stage, list);
      const at = { cells: list };
      await axe(stage, report, at);
      await marks(stage, report, contract, at);
      await targets(stage, report, { ...at, strict: true });
      const refs = await stage.page.evaluate((count) => {
        const { refs, stops } = window.trueline;
        const seen = {};
        return stops().filter((r) => {
          const cell = refs[r].closest("[data-cell]")?.dataset.cell;
          seen[cell] = (seen[cell] ?? 0) + 1;
          return cell !== undefined && (cell < count.single || cell >= count.grid) && seen[cell] <= 3;
        });
      }, { single: all ? single.length : list.length, grid: all ? grid.length : 0 });
      await rings(stage, report, refs, at);
      await stage.call("blur");
      for (const [state, forced] of [["hover", ["hover"]], ["pressed", ["hover", "active"]]]) {
        if (!contract.states.includes(state)) continue;
        await stage.force(forced);
        await axe(stage, report, { ...at, state, rules: ["color-contrast"] });
        await marks(stage, report, contract, { ...at, state });
      }
      if (!opens(contract)) return;
      for (const props of all ? every.slice(0, MOST_OPEN) : [{}]) {
        const cell = { example: "default", props };
        if (await open(stage, cell)) await opened(stage, cell);
      }
    });

  async function opened(stage, cell) {
    const at = { cells: [cell], state: "open" };
    await axe(stage, report, { ...at, opened: true });
    await marks(stage, report, contract, { cells: at.cells });
    await targets(stage, report, { ...at, strict: true });
    if (Object.keys(cell.props).length) return;
    // Moving on inside it shows each stop with and without focus.
    const forward = Object.entries(contract.accessibility.keys ?? {}).find(([, a]) => a === "next")?.[0] ?? "Tab";
    const popup = (await stage.call("popups"))[0];
    for (let i = 0; i < 3; i++) {
      const ref = await stage.call("active");
      if (ref < 0 || !(await stage.call("inside", ref, popup)) || (await stage.accessible(ref)).role === contract.accessibility.role) {
        await stage.press(forward);
        await stage.call("idle");
        continue;
      }
      const frames = [];
      for (let up = 0; up < 3; up++) frames.push(await stage.call("around", ref, up, false));
      const after = [];
      for (const frame of frames) after.push(frame && (await stage.picture(frame)));
      await stage.press(forward);
      await stage.call("idle");
      const same = await stage.call("around", ref, 0, false);
      const next = await stage.call("active");
      if (next === ref || !same || same.y !== frames[0]?.y || same.width !== frames[0].width) continue;
      const seen = [];
      for (const [i, frame] of frames.entries()) {
        // Where focus went shows a mark of its own.
        if (!frame || (i && next >= 0 && (await stage.call("touches", next, frame)))) break;
        seen.push(difference(await stage.picture(frame), after[i]));
      }
      await judge(stage, report, ref, clearest(seen), at);
    }
    // The chosen or pointed at item has other colours than the rest.
    const item = await stage.call("item", popup);
    if (item < 0) return;
    await stage.point(item);
    await stage.call("idle");
    await axe(stage, report, { cells: at.cells, state: "hover", opened: true, rules: ["color-contrast"] });
    await marks(stage, report, contract, { cells: at.cells, state: "hover" });
  }

  const behaviour = job("keys and focus", async (stage, { examples }) => {
    await stage.set("light");
    await new Behaviour(stage, report, contract, examples).run(cells(single));
  });

  const sizes = job("small screens", async (stage, { few }) => {
    await stage.set("light");
    await layout(stage, report, { cells: few, show: () => show(stage, few) });
    if (opens(contract) && (await open(stage, { props: {} }))) {
      await layout(stage, report, { cells: [{ example: "default", props: {} }], show: () => open(stage, { props: {} }), opened: true });
    }
  });

  const fingers = job("touch", async (stage, { few }) => {
    await stage.set("light");
    await show(stage, few);
    await touch(stage, report, { cells: few });
    if (opens(contract) && (await open(stage, { props: {} }))) await touch(stage, report, { cells: [{ example: "default", props: {} }] });
  });

  const mirrored = job("right to left", async (stage, { few }) => {
    const compare = async (list, put) => {
      await stage.set("light");
      await put();
      const left = await stage.call("starts");
      await stage.set("right-to-left");
      report.modes.add("right-to-left");
      await put();
      const right = await stage.call("starts");
      if (left.length !== right.length || left.some((l, i) => l.tag !== right[i].tag)) {
        return report.skip("right-to-left", "The example shows other elements in this direction, so they could not be compared.");
      }
      report.count("right-to-left", left.length);
      for (const [i, l] of left.entries()) {
        const r = right[i];
        let off = null;
        if (Math.abs(l.own - r.own) > 2) off = "own";
        else if (l.line !== null && r.line !== null && Math.abs(l.line - r.line) > 2) off = "line";
        else if (l.arrow && l.flipped === r.flipped) off = "arrow";
        if (!off) continue;
        const at = await stage.call("describe", r.el);
        report.add({
          rule: "right-to-left", level: "warn", at, cell: list[at.cell], mode: "right-to-left",
          what: { arrow: l.arrow, own: "position", line: "text" }[off],
          message: {
            own: `Is ${Math.round(Math.abs(l.own - r.own))} px from where it should be when the text runs from right to left. Use start and end instead of left and right.`,
            line: "Its text stays on the left when it runs from right to left. Use start and end instead of left and right.",
            arrow: "The arrow still points the same way when the text runs from right to left. Mirror it if it points forward or back.",
          }[off],
        });
      }
    };
    await compare(few, () => show(stage, few));
    if (opens(contract) && (await open(stage, { props: {} }))) await compare([{ example: "default", props: {} }], () => open(stage, { props: {} }));
  });

  const forced = job("forced colours", async (stage, { few }) => {
    await stage.set("light");
    const list = few.slice(0, 1);
    const ref = await new Behaviour(stage, report, contract, ["default"]).start();
    if (ref === null) return;
    // Only what has an edge can lose it.
    const edged = EDGED.includes(contract.accessibility.role) && (await outlined(stage, ref));
    await stage.set("forced-colors");
    report.modes.add("forced-colors");
    await stage.call("idle");
    await rings(stage, report, [ref], { cells: list });
    await stage.call("blur");
    if (edged) {
      report.count("forced-colors");
      if (!(await outlined(stage, ref))) {
        const at = await stage.call("describe", ref);
        report.add({
          rule: "forced-colors", level: contract.accessibility.role === "button" ? "warn" : "block",
          at, what: "edge", wcag: "1.4.11 AA", mode: "forced-colors",
          message: "Has no visible edge when the system replaces the colours. Give it a border. It may be transparent, because the system gives it a colour.",
        });
      }
    }
    if (!contract.states.some((s) => s === "checked" || s === "selected")) return;
    for (const other of await stage.call("choices")) {
      const before = await stage.snapshot();
      const picture = async () => {
        await stage.page.mouse.move(0, 0);
        await stage.call("blur");
        await stage.call("idle");
        return stage.picture(await stage.call("frame", other, 2));
      };
      const off = await picture();
      await stage.click(other);
      const after = await stage.call("settle", before, 300);
      if (before.checked === after.checked && before.selected === after.selected && before.pressed === after.pressed) continue;
      report.count("forced-colors");
      const { changed, clear } = difference(off, await picture());
      // Another size is a difference as well.
      if (clear >= 6 || changed === Number.POSITIVE_INFINITY) return;
      const at = await stage.call("describe", other);
      return report.add({
        rule: "forced-colors", at, what: "chosen", wcag: "1.4.1 A", mode: "forced-colors",
        message: "Looks the same on and off when the system replaces the colours. Show it with a shape, such as a tick or a border.",
      });
    }
  });

  const motion = job("reduced motion", async (stage, { few }) => {
    await stage.set("reduced-motion");
    report.modes.add("reduced-motion");
    const look = async (list) => {
      await new Promise((r) => setTimeout(r, 400));
      report.count("reduced-motion");
      const moving = await stage.call("moving");
      for (const ref of moving) {
        const at = await stage.call("describe", ref);
        report.add({
          rule: "reduced-motion", level: "warn", at, wcag: "2.3.3 AAA", cell: list[at.cell], mode: "reduced-motion",
          message: "Keeps moving for people who asked for less movement. Stop the animation when reduced motion is on.",
        });
      }
    };
    await show(stage, few, { moving: true });
    await look(few);
    if (!opens(contract) || !(await open(stage, { props: {} }))) return;
    await stage.call("still", false);
    await look([{ example: "default", props: {} }]);
  });

  const special = { "right-to-left": mirrored, "forced-colors": forced, "reduced-motion": motion };
  return [
    behaviour,
    ...modes.filter((m) => !special[m]).map((m) => look(m, !SUBTLE.has(m))),
    sizes,
    ...(contract.accessibility.target?.touch ? [{ ...fingers, touch: true }] : []),
    ...modes.filter((m) => special[m]).map((m) => special[m]),
  ];
}

/** Whether at least half of its outline can be told from what is around it. An edge may belong to the box around it. */
async function outlined(stage, ref) {
  let own;
  for (let up = 0; up < 3; up++) {
    const frame = await stage.call("around", ref, up);
    if (!frame || frame.box.height > (own ??= frame.box.height) + 30) return false;
    const image = await stage.picture(frame);
    const { x, y, width, height } = frame.box;
    const paper = image.at(0, 0);
    const line = (px, py, dx, dy) => {
      for (let n = -3; n <= 3; n++) {
        const [qx, qy] = [Math.round(px + dx * n), Math.round(py + dy * n)];
        if (qx >= 0 && qy >= 0 && qx < image.width && qy < image.height && ratio(image.at(qx, qy), paper) >= 3) return true;
      }
      return false;
    };
    let [hit, all] = [0, 0];
    for (let i = 2; i < 18; i++) {
      const [px, py] = [x + (width * i) / 20, y + (height * i) / 20];
      const sides = [line(px, y, 0, 1), line(px, y + height - 1, 0, 1), line(x, py, 1, 0), line(x + width - 1, py, 1, 0)];
      all += sides.length;
      hit += sides.filter(Boolean).length;
    }
    if (hit / all >= 0.5) return true;
  }
  return false;
}
