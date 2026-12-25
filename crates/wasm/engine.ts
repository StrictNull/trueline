/**
 * Trueline's engine, compiled to WebAssembly. The same code as the command line, so the two always agree.
 *
 *   const engine = await loadEngine();
 *   const { css, notes } = engine.build({ brand: "#ffd400", radius: 24 });
 *
 * Works in browsers and in Node. Keep the three .wasm files next to this one. `engine.wasm` is loaded at
 * once, the other two when they are needed. A mistake in the input throws an Error that says what is wrong.
 */

export type Recipe = {
  /** Any opaque CSS colour. */
  brand: string;
  accent: string | null;
  /** `hue` is 0 to 360, or null to follow the brand. `strength` is 0 to 1. */
  neutral: { hue: number | null; strength: number };
  "main-action": "brand" | "ink";
  surfaces: "flat" | "layered" | "tinted";
  /** Corner of a card in pixels, 0 to 24. */
  radius: number;
  pill: boolean;
  density: "compact" | "comfortable" | "spacious";
  /** `base` is 14 to 20 px, `ratio` 1.05 to 1.5 and `weight` 400 to 900. A font that is null follows the system, or the text. */
  type: { base: number; ratio: number; text: string | null; heading: string | null; code: string | null; weight: number };
  /** `width` is 1 to 4 px. */
  border: { width: number; lines: "faint" | "normal" | "strong" | "ink" };
  shadow: "none" | "soft" | "crisp" | "hard";
  motion: "none" | "calm" | "quick" | "springy";
  contrast: "standard" | "high";
};

/** Some of the choices. The rest get their default. */
export type RecipeInput = {
  [K in keyof Recipe]?: Recipe[K] extends string | number | boolean | null ? Recipe[K] : Partial<Recipe[K]>;
};

/** A recipe, or its code, such as `1-bffd400-r24`. */
export type Source = RecipeInput | string;

export type Pair = {
  foreground: string;
  background: string;
  /** Rounded down to two decimals. */
  ratio: number;
  min: number;
  passes: boolean;
};

export type Mode = {
  theme: "light" | "dark";
  contrast: "standard" | "more";
  /** Token path to hex colour, for example `color.action.primary.bg`. */
  colors: Record<string, string>;
  pairs: Pair[];
};

export type Build = {
  code: string;
  /** Every choice, with the defaults filled in. */
  recipe: Recipe;
  /** What the engine decided on its own, in sentences for people. */
  notes: string[];
  /** Path inside `design/` to the text of the file. */
  files: Record<string, string>;
  /** The Tailwind 4 stylesheet. */
  css: string;
  modes: Mode[];
};

export type Preset = { name: string; title: string; description: string; code: string; recipe: Recipe };
export type Format = { name: string; title: string; language: string };
export type ExportedFile = { path: string; text: string };

/** A small change that makes a pair of colours pass. */
export type ContrastOption = {
  change: "foreground" | "background";
  description: string;
  value: string;
  hex: string;
  ratio: number;
};
export type Contrast = { ratio: number; passes: boolean; options: ContrastOption[] };
export type Deficiency = "protanopia" | "deuteranopia" | "tritanopia";

export type Finding = {
  rule: string;
  level: "block" | "warn";
  /** Only when it blocks. `existing` is in the baseline. */
  status?: "new" | "existing";
  file: string;
  line: number;
  column: number;
  found: string;
  message: string;
  wcag?: string;
  fix?: { by: "trueline" | "agent" | "person"; replace?: string; options?: ContrastOption[] };
};

export type ContractProblem = { line: number; path: string; message: string };
/** The contract has the same shape as the YAML file. */
export type ContractResult = { contract: Record<string, unknown> } | { problems: ContractProblem[] };

export type Engine = {
  build(source?: Source): Build;
  presets(): Preset[];
  /** `min` is 4.5 unless given. Use 3 for icons, lines and large text. */
  contrast(foreground: string, background: string, min?: number): Contrast;
  /** The colours as someone with this colour vision deficiency sees them. */
  vision(colors: string[], deficiency: Deficiency): string[];
  formats(): Promise<Format[]>;
  exportTo(format: string, source?: Source): Promise<ExportedFile[]>;
  /** Checks pasted TSX against the theme in `css`. */
  check(file: string, source: string, css: string): Promise<Finding[]>;
  contract(yaml: string): Promise<ContractResult>;
};

type Exports = {
  memory: WebAssembly.Memory;
  alloc(length: number): number;
  free(at: number, length: number): void;
  call(at: number, length: number): bigint;
};
type Call = (input: object) => unknown;

// Written out one by one, because bundlers only find files that are named like this.
const files = {
  engine: () => new URL("./engine.wasm", import.meta.url),
  exporter: () => new URL("./exporter.wasm", import.meta.url),
  checker: () => new URL("./checker.wasm", import.meta.url),
};

async function compile(url: URL): Promise<WebAssembly.Module> {
  if (url.protocol === "file:") {
    const { readFile } = await import(/* @vite-ignore */ "node:fs/promises");
    return WebAssembly.compile(await readFile(url));
  }
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url} could not be loaded: ${response.status}`);
  return WebAssembly.compile(await response.arrayBuffer());
}

async function start(name: keyof typeof files): Promise<Call> {
  const module = await compile(files[name]());
  const open = () => new WebAssembly.Instance(module).exports as Exports;
  let wasm = open();
  const run = (input: object): string => {
    const bytes = new TextEncoder().encode(JSON.stringify(input));
    const at = wasm.alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
    const answer = BigInt.asUintN(64, wasm.call(at, bytes.length));
    const [from, length] = [Number(answer >> 32n), Number(answer & 0xffffffffn)];
    const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, from, length));
    wasm.free(from, length);
    return text;
  };
  return (input) => {
    let text: string;
    try {
      text = run(input);
    } catch (cause) {
      // The engine stopped halfway, so its memory cannot be trusted. The next call gets a new one.
      wasm = open();
      throw new Error("The engine stopped on this input. This is a bug in Trueline.", { cause });
    }
    const answer = JSON.parse(text);
    if (typeof answer?.error === "string") throw new Error(answer.error);
    return answer;
  };
}

const started: Partial<Record<keyof typeof files, Promise<Call>>> = {};

/** Starts a file the first time and shares it after that. A failed start is tried again. */
function use(name: keyof typeof files): Promise<Call> {
  return (started[name] ??= start(name).catch((error: unknown) => {
    delete started[name];
    throw error;
  }));
}

const from = (source: Source = {}) => (typeof source === "string" ? { code: source } : { recipe: source });

export async function loadEngine(): Promise<Engine> {
  const call = await use("engine");
  return {
    build: (source) => call({ cmd: "build", ...from(source) }) as Build,
    presets: () => call({ cmd: "presets" }) as Preset[],
    contrast: (foreground, background, min = 4.5) => call({ cmd: "contrast", foreground, background, min }) as Contrast,
    vision: (colors, deficiency) => call({ cmd: "vision", colors, deficiency }) as string[],
    formats: async () => (await use("exporter"))({ cmd: "formats" }) as Format[],
    exportTo: async (format, source) => (await use("exporter"))({ cmd: "export", format, ...from(source) }) as ExportedFile[],
    check: async (file, source, css) => (await use("checker"))({ cmd: "check", file, source, css }) as Finding[],
    contract: async (yaml) => (await use("checker"))({ cmd: "contract", yaml }) as ContractResult,
  };
}
