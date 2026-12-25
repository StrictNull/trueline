// A page that is already running: axe in every mode, then design, focus, sizes and layout.
import { design } from "./design.mjs";
import { axe, covered, layout, rings, targets } from "./look.mjs";

/** How far focus is followed, how many marks for it are measured, and how many of one kind. */
const MOST_STOPS = 300;
const MOST_MARKS = 80;
const MOST_ALIKE = 5;

export function jobs(url, report, modes, { session, click = [] } = {}) {
  /** Opens the page and what is behind these names, and gives the address where that ended. */
  const open = async (stage, mode) => {
    await stage.set(mode);
    await stage.visit(url);
    await stage.set(mode);
    await stage.quiet();
    stage.arrived(url, session);
    await stage.call("still", true);
    for (const name of click) await stage.pick(name);
    await stage.call("keep");
    return stage.page.url();
  };
  const looks = modes.map((mode) => ({
    name: `${url}: ${mode}`,
    async run(stage) {
      const here = await open(stage, mode);
      report.modes.add(mode);
      await axe(stage, report, { cells: [] });
      stage.arrived(here, session);
    },
  }));
  const use = {
    name: `${url}: focus and layout`,
    async run(stage) {
      await open(stage, "light");
      await design(stage, report);
      await targets(stage, report, { cells: [] });
      await stops(stage, report);
      const show = async () => {
        await stage.call("putBack");
        await stage.page.waitForTimeout(150);
      };
      await layout(stage, report, { cells: [], show });
    },
  };
  return [...looks, use];
}

/** Goes through the page with Tab, and looks at each stop with and without focus. */
async function stops(stage, report) {
  await stage.page.evaluate(() => scrollTo(0, 0));
  const seen = new Set();
  const kinds = new Map();
  let [measured, alike, left] = [0, 0, 0];
  let stuck = 0;
  let last = -1;
  while (seen.size < MOST_STOPS) {
    await stage.press("Tab");
    await stage.call("idle");
    const ref = await stage.call("active");
    if (ref === last && ref >= 0) {
      // A dialog with one control keeps the focus there, as it should.
      if (await stage.call("enclosed", ref)) break;
      if (++stuck < (await stage.call("patience", ref))) continue;
      const at = await stage.call("describe", ref);
      report.add({
        rule: "focus-trap", at, wcag: "2.1.2 A",
        message: "Focus stays here when Tab is pressed, so people who use the keyboard cannot go on.",
      });
      break;
    }
    stuck = 0;
    if (ref < 0) break;
    if (seen.has(ref)) {
      if (!(await stage.call("enclosed", ref))) {
        const at = report.spot(await stage.call("describe", ref));
        report.skip("focus-visible", `After ${seen.size} stops Tab goes back to ${at}. What it never came to was not tested.`);
      }
      break;
    }
    seen.add(last = ref);
    report.count("focus-order");
    if ((await stage.call("framed", ref)) || (await stage.call("guarded"))) continue;
    // The links of a long menu are all the same, and what comes after them is not.
    const kind = await stage.call("kind", ref);
    kinds.set(kind, (kinds.get(kind) ?? 0) + 1);
    if (kinds.get(kind) > MOST_ALIKE && ++alike) continue;
    if (measured === MOST_MARKS && ++left) continue;
    measured++;
    await rings(stage, report, [ref], { cells: [], strict: false });
    // That can take the focus away, and then the next Tab starts from the box that was scrolled to last.
    if ((await stage.call("active")) !== ref) await stage.focus(ref);
  }
  await covered(stage, report, [...seen]);
  if (alike) report.skip("focus-visible", `${alike} stops were not measured, because they are written like ${MOST_ALIKE} others that were.`);
  if (left) report.skip("focus-visible", `${left} stops were not measured, because ${MOST_MARKS} others were.`);
  if (seen.size === MOST_STOPS) report.skip("focus-visible", `Only the first ${MOST_STOPS} stops were tested.`);
  const early = () => [...document.querySelectorAll("[tabindex]")].filter((el) => el.tabIndex > 0).map(window.trueline.ref);
  for (const ref of await stage.page.evaluate(early)) {
    const at = await stage.call("describe", ref);
    report.add({
      rule: "tab-order", at, wcag: "2.4.3 A",
      message: "Jumps ahead of everything else in the tab order. Remove the positive `tabindex` and put it in the right place in the page.",
    });
  }
}
