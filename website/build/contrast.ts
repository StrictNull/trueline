// Measures every pair of colours in this website's tokens, for the chart on the front page: `bun build/contrast.ts <trueline>`
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";

type Pair = { foreground: string; background: string; ratio: number; min: number };
type Mode = Record<string, string>;
type Exported = { modes: { tokens: Record<string, { css: string }> }[] };

const trueline = process.argv[2] ?? "trueline";
const ask = (...args: string[]) => JSON.parse(execFileSync(trueline, args, { encoding: "utf8", maxBuffer: 1e9 }));
const measured: { mode: Mode; pairs: Pair[] }[] = ask("tokens", "design/tokens.resolver.json", "--json");
const names = (ask("export", "json") as Exported).modes[0]!.tokens;

// Density and motion change no colours.
const modes = measured.filter(({ mode }) => mode.density === "comfortable" && mode.motion === "full");
const chart = modes[0]!.pairs.map(({ foreground, background, min }) => ({
  foreground,
  background,
  color: names[foreground]!.css,
  on: names[background]!.css,
  min,
  ratio: Object.fromEntries(
    modes.map(({ mode, pairs }) => [
      `${mode.theme}-${mode.contrast}`,
      pairs.find((p) => p.foreground === foreground && p.background === background)!.ratio,
    ]),
  ),
}));
writeFileSync("src/data/contrast.json", `${JSON.stringify(chart, null, 2)}\n`);
console.log(chart.length, "pairs in", modes.length, "modes");
