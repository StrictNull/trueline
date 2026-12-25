// Every check has a broken example that must be caught and a correct one that must stay quiet.
import assert from "node:assert/strict";
import { before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "../index.mjs";
import { BUTTON, contract } from "./contracts.mjs";

const app = fileURLToPath(new URL("app", import.meta.url));

const boolean = { type: "boolean", default: false };
const TONES = contract("button", { keys: BUTTON.accessibility.keys }, { tone: { values: ["brand", "plain"], default: "brand" }, disabled: boolean }, ["rest", "hover", "focus", "pressed", "disabled"]);
const TOUCH = contract("button", { keys: BUTTON.accessibility.keys, target: { min: "size.target.min", touch: "size.target.touch" } });
const LABEL = {
  ...contract("button", { keys: BUTTON.accessibility.keys, contrast: [{ part: "label", on: "root", min: 4.5 }] }),
  tokens: { ...BUTTON.tokens, label: { color: "color.action.primary.fg" } },
};
const LOADING = contract("button", { keys: BUTTON.accessibility.keys, loading: { announce: "busy", "keeps-focus": true, "keeps-name": true, "blocks-activation": true } }, { loading: boolean }, ["rest", "focus", "loading"]);
const CHECK = contract("checkbox", { keys: { Space: "toggle" }, contrast: [{ part: "root.border", on: "color.surface.page", min: 3 }] }, { disabled: boolean }, ["rest", "focus", "checked", "disabled"]);
const SLIDER = contract("slider", { keys: { ArrowRight: "increase", ArrowUp: "increase", ArrowLeft: "decrease", Home: "first", End: "last" } });
const TABS = contract("tablist", { keys: { ArrowRight: "next", ArrowLeft: "previous", Home: "first", End: "last" } }, {}, ["rest", "focus", "selected"]);
const FIELD = contract("textbox", {}, {}, ["rest", "focus", "invalid"]);
const LAYER = contract("dialog", {
  keys: { Escape: "close", Tab: "next", "Shift+Tab": "previous" },
  focus: { visible: true, "starts-on": "the first control", "stays-inside": true, "returns-to": "trigger" },
  "page-behind": { readable: false },
}, {}, ["closed", "open", "focus"]);
const TEXT = contract("none", { name: { required: false } });

/** What is broken, the rule that has to find it, words that have to be in the finding, and correct ones to compare with. */
const CASES = [
  [BUTTON, "good", [
    ["throws", "render-error", /Cannot read the order/],
    ["wrongRole", "contract-role", /role is button/],
    ["noName", "control-name", /button/i],
    ["deafToSpace", "contract-keys", /Pressing Space does nothing/],
    ["noRing", "focus-visible", /Nothing changes/],
    ["faintRing", "focus-visible", /1\.4\d:1 .* needs 3:1/],
    ["thinRing", "focus-visible", /1 px thick/],
    ["roundThinRing", "focus-visible", /1 px thick/],
    ["faintRingAndEdge", "focus-visible", /1\.4\d:1 .* needs 3:1/],
    ["clippedRing", "focus-visible", /needs 3:1/],
    ["shadowRing", "focus-visible", /Nothing changes .* in forced colors mode/],
    ["faintHover", "contrast-text", /when hovered/],
    ["faintPress", "contrast-text", /when pressed/],
    ["seeThrough", "contrast-text", /needs 4\.5:1/],
    ["faintIcon", "contrast-ui", /needs 3:1/],
    ["keyTrap", "focus-trap", /does not come out again with Tab/],
    ["smallTarget", "target-size", /18 by 18 px/, "warn"],
    ["crowded", "target-size", /further away/, "block"],
  ], ["named", "shadowRingAndOutline", "outerRing", "roundRing", "iconOnPlate"]],
  [TONES, "toned", [
    ["oneToneFaint", "contrast-text", /Seen with tone plain/],
    ["stillWorks", "disabled-state", /A click still works/],
    ["notAnnounced", "disabled-state", /do not hear that it is disabled/],
  ], []],
  [LABEL, "paleIcon", [["paleLabel", "contrast-text", /needs 4\.5:1/], ["paleIconAlone", "contrast-ui", /needs 3:1/]], []],
  [TOUCH, "roomy", [["lowOnTouch", "target-size", /On a touch screen .* 38 px high/, "warn"]], []],
  [LOADING, "loads", [
    ["loadsWider", "loading-state", /Keep the size/],
    ["loadsNameless", "loading-state", /The name changes from "Save changes"/],
    ["loadsAway", "loading-state", /Loses focus/],
    ["loadsQuietly", "loading-state", /do not hear that it is busy/],
    ["loadsAndWorks", "loading-state", /still works while it is loading/],
  ], []],
  [CHECK, "check", [
    ["checkFlat", "forced-colors", /same on and off/],
    ["checkEdgeless", "forced-colors", /no visible edge/],
    ["checkFaint", "contrast-ui", /1\.4\d:1 and needs 3:1/],
  ], []],
  [SLIDER, "slider", [["sliderDeaf", "contract-keys", /ArrowUp .* makes the value higher/]], []],
  [TABS, "tabs", [["tabsWithoutHome", "contract-keys", /Home .* first one/]], []],
  [FIELD, "field", [
    ["fieldUnconnected", "invalid-state", /no visible text is connected/],
    ["fieldNoRing", "focus-visible", /Only the text cursor/, "warn"],
    ["fieldNoLabel", "field-label", /./],
  ], []],
  [LAYER, "layer", [
    ["layerWithoutStart", "focus-start", /stays outside/],
    ["layerWithoutEscape", "contract-keys", /Pressing Escape .* closes it/],
    ["layerWithoutReturn", "focus-return", /does not go back/],
    ["layerWithoutInside", "focus-inside", /leaves it with/],
    ["layerWithoutBehind", "page-behind", /still read the page behind/],
    ["layerWrongRole", "contract-role", /role is dialog/],
    ["layerTooWide", "reflow", /320 px wide/],
    ["layerCutOff", "zoom", /Cannot be reached by scrolling at 200% zoom/],
    ["smallLayerWithoutEscape", "contract-keys", /Pressing Escape .* closes it/],
  ], ["nativeLayer", "layerOnSmallScreens", "layerThatScrolls", "layerWithScrollArea", "layerWithSlides", "layerThatFolds"]],
  [TEXT, "text", [
    ["tooWide", "reflow", /past the side on a screen 320 px wide/],
    ["cutOff", "reflow", /cut off/],
    ["tight", "text-spacing", /cut off with wider text spacing/],
    ["collides", "reflow", /overlaps/],
    ["pushedLeft", "right-to-left", /40 px from where it should be/, "warn"],
    ["leftText", "right-to-left", /stays on the left/, "warn"],
    ["arrow", "right-to-left", /arrow still points/, "warn"],
    ["spins", "reduced-motion", /Keeps moving/, "warn"],
  ], ["pushedStart", "mirroredArrow", "calm", "fades", "linkInText"]],
];

describe("components", () => {
  let result;
  before(async () => {
    const pick = (names) => CASES.flatMap(([contract, ...group]) => names(...group).map((name) => ({ name, path: `cases/${name}`, example: `cases/${name}`, contract })));
    // The broken ones are found without the modes that change little, and that saves a third of the time.
    const broken = await run({
      app, css: "src/styles.css", modes: ["light", "right-to-left", "reduced-motion", "forced-colors"], components: pick((_, bad) => bad.map(([name]) => name)),
    });
    const aliased = { name: "aliased", path: "src/aliased.tsx", example: "design/examples/aliased.tsx", contract: BUTTON };
    const correct = await run({ app, css: "src/styles.css", components: [...pick((good, _, more) => [good, ...more]), aliased] });
    result = { findings: [...broken.findings, ...correct.findings], tested: [...broken.tested, ...correct.tested] };
  }, { timeout: 170_000 });

  test("a problem with contrast names both colours", () => {
    for (const [name, rule] of [["faintRing", "focus-visible"], ["faintRingAndEdge", "focus-visible"], ["faintIcon", "contrast-ui"], ["faintHover", "contrast-text"], ["seeThrough", "contrast-text"]]) {
      const { colors } = tested(name).findings.find((f) => f.rule === rule);
      assert.ok(colors.length && colors.flat().every((c) => /^#[0-9a-f]{6}$/.test(c)) && colors.every((pair) => pair.length === 2), `${name}: ${JSON.stringify(colors)}`);
    }
    assert.equal(tested("noRing").findings.find((f) => f.rule === "focus-visible").colors, undefined);
  });

  test("an icon in a part of the contract is reported once", () => {
    assert.deepEqual(tested("paleIconAlone").findings.map((f) => f.found), ['<svg> "icon" in thing-label: #5b7fe0 on #1d4ed8']);
  });

  test("an example outside of what tsconfig.json includes finds its component by the alias", () => {
    assert.deepEqual(result.findings.filter((f) => f.file.includes("aliased")), []);
    assert.ok(Object.keys(result.tested.find((t) => t.name === "aliased").checks).length > 5, "it was tested");
  });

  const tested = (name) => ({ ...result.tested.find((t) => t.name === name), findings: result.findings.filter((f) => f.file === `cases/${name}`) });
  for (const [, good, bad, more] of CASES) {
    for (const [name, rule, words, level = "block"] of bad) {
      test(`${name} is caught by ${rule}`, () => {
        const { findings } = tested(name);
        const hit = findings.find((f) => f.rule === rule && words.test(f.message) && f.level === level);
        assert.ok(hit, `found ${JSON.stringify(findings, null, 1)}, skipped ${JSON.stringify(tested(name).skipped)}`);
      });
    }
    for (const name of [good, ...more]) {
      test(`${name} is quiet`, () => {
        assert.deepEqual(tested(name).findings, []);
        assert.ok(Object.keys(tested(name).checks).length > 5, "it was tested");
      });
    }
  }
});
