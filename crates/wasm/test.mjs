// Tests a built engine from Node, through engine.ts: node crates/wasm/test.mjs <folder that build.sh wrote>
import assert from "node:assert/strict";
import { resolve } from "node:path";
import test from "node:test";
import { pathToFileURL } from "node:url";

const folder = resolve(process.argv[2] ?? ".");
const { loadEngine } = await import(pathToFileURL(`${folder}/engine.ts`));
const engine = await loadEngine();

test("build takes a recipe, a code or nothing", () => {
  const built = engine.build({ brand: "#ffd400", radius: 24, type: { heading: "Space Grotesk" } });
  assert.equal(built.code, "1-bffd400-r24-fhSpace_Grotesk");
  assert.deepEqual(engine.build(built.code), built);
  assert.deepEqual(engine.build(built.recipe), built);
  assert.equal(engine.build().code, "1");
  assert.match(built.css, /@theme/);
  assert.match(built.notes.join("\n"), /White text on #ffd400 would be 1.4:1/);
  assert.ok(built.files["tokens/semantic.json"].startsWith("{"));
  assert.deepEqual(built.modes.map((m) => `${m.theme} ${m.contrast}`), ["light standard", "dark standard", "light more", "dark more"]);
  for (const mode of built.modes) {
    assert.match(mode.colors["color.action.primary.bg"], /^#[0-9a-f]{6}$/);
    assert.ok(mode.pairs.length > 40 && mode.pairs.every((p) => p.passes));
  }
});

test("every starting point builds", () => {
  const presets = engine.presets();
  assert.equal(presets.length, 6);
  for (const p of presets) assert.deepEqual(engine.build(p.code).recipe, p.recipe);
});

test("contrast and vision", () => {
  const { ratio, passes, options } = engine.contrast("#999", "#fff");
  assert.ok(ratio > 2.8 && ratio < 2.9 && !passes && options.length > 0);
  assert.ok(options.every((o) => o.ratio >= 4.5));
  assert.equal(engine.contrast("#888", "#fff", 3).passes, true);
  const [red, green] = engine.vision(["#d00000", "#00a000"], "deuteranopia");
  assert.ok(/^#[0-9a-f]{6}$/.test(red) && red !== green && red !== "#d00000");
});

test("every format exports", async () => {
  const formats = await engine.formats();
  assert.ok(formats.length > 0);
  for (const f of formats) {
    const files = await engine.exportTo(f.name, { brand: "#ffd400" });
    assert.ok(files.length > 0 && files.every((file) => file.path && file.text), f.name);
  }
});

test("check finds a hard-coded colour and contract reads YAML", async () => {
  const { css } = engine.build();
  const findings = await engine.check("card.tsx", 'export const A = () => <p className="bg-[#123456] text-foreground">Hi</p>;', css);
  assert.ok(findings.some((f) => f.found.includes("#123456") && f.line === 1), JSON.stringify(findings));
  assert.deepEqual(await engine.check("card.tsx", 'export const A = () => <p className="text-foreground">Hi</p>;', css), []);
  const result = await engine.contract("name: [");
  assert.ok("problems" in result && result.problems[0].message);
});

test("mistakes are errors that say what is wrong", async () => {
  assert.throws(() => engine.build({ brand: "nope" }), /not a CSS colour/);
  assert.throws(() => engine.build({ radius: 99 }), /from 0 to 24/);
  assert.throws(() => engine.build({ colour: "#fff" }), /unknown field `colour`/);
  assert.throws(() => engine.build("hello"), /not a recipe code/);
  assert.throws(() => engine.contrast("#fff", ""), /not a CSS colour/);
  assert.throws(() => engine.vision(["#fff"], "none"), /Use one of protanopia/);
  await assert.rejects(engine.exportTo("fax"), /fax/);
  assert.equal(engine.build().code, "1");
});

test("the engine starts again after it stopped", async () => {
  const { css } = engine.build();
  await assert.rejects(engine.check("deep.tsx", `const a = ${"(".repeat(200_000)}`, css), /engine stopped/);
  assert.equal((await engine.check("a.tsx", 'const a = <p className="bg-[#fff]">Hi</p>;', css)).length, 1);
});

test("a warm build is quick", () => {
  const times = [];
  for (let radius = 0; radius < 25; radius++) {
    const start = performance.now();
    engine.build({ brand: "#1a7f64", radius });
    times.push(performance.now() - start);
  }
  times.sort((a, b) => a - b);
  console.log(`build: ${times[12].toFixed(1)} ms in the middle, ${times[24].toFixed(1)} ms at worst`);
  assert.ok(times[12] < 200);
});
